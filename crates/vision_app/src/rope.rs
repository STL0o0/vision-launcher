//! What hangs over the front page: a rope from edge to edge with a photo of every world on it, two
//! lanterns, and the petals that drift past. It moves only while there is something to see
use std::cell::RefCell;
use std::time::{Duration, Instant};

use iced::advanced::text::{Alignment, LineHeight, Shaping};
use iced::alignment::Vertical;
use iced::widget::canvas::{self, Action, Cache, Canvas, Frame, Geometry, LineCap, LineDash, Path, Stroke};
use iced::{Color, Element, Event, Fill, Font, Point, Radians, Rectangle, Renderer, Size, Theme, Vector, mouse, window};
use iced::widget::image;

use crate::ui::{Colors, cut, fade, mix};
use crate::{App, Message, art};

const PAPER: Color = Color::from_rgb8(0xF6, 0xEF, 0xE2);
const PETAL: Color = Color::from_rgb8(0xF3, 0xB6, 0xD3);

/// How wide the chosen photo is, the others, and the room between two
const BIG: f32 = 196.0;
const SMALL: f32 = 128.0;
const GAP: f32 = 22.0;
/// Between the paper's edge and the picture
const EDGE: f32 = 8.0;
/// A photo's picture is this much as high as it is wide
const HIGH: f32 = 0.86;
/// The most photos on the rope
const MOST: usize = 8;

/// How low the rope hangs at `x`
fn rope(width: f32, x: f32) -> f32 {
    let along = (x / width.max(1.0)).clamp(0.0, 1.0);
    70.0 + 4.0 * 60.0 * along * (1.0 - along)
}

/// Where the photos begin, right of the front page's words
fn start(width: f32) -> f32 {
    width * 0.4 + 40.0
}

/// How many photos have room
fn room(width: f32) -> usize {
    let free = width - 28.0 - start(width) - BIG;
    (1 + (free / (SMALL + GAP)).max(0.0) as usize).min(MOST)
}

/// The worlds that have a photo, the newest first, and the main menu at the end. The chosen one is
/// always there
fn shown(app: &App, room: usize) -> Vec<Option<usize>> {
    let worlds = room.saturating_sub(1).max(1).min(app.worlds.len());
    let mut list: Vec<Option<usize>> = (0..worlds).map(Some).collect();
    let picked = app.worlds.iter().position(|world| app.pick.as_ref() == Some(&world.folder));
    if let (Some(at), Some(last)) = (picked, list.last_mut())
        && at >= worlds
    {
        *last = Some(at);
    }
    if picked.is_none() || list.len() < room {
        list.truncate(room.saturating_sub(1));
        list.push(None);
    }
    list
}

struct Photo {
    picture: image::Handle,
    name: String,
    pick: Option<String>,
    chosen: bool,
}

struct Rope<'a> {
    app: &'a App,
    c: Colors,
}

/// A photo as it hangs now
#[derive(Clone, Copy)]
struct Place {
    x: f32,
    y: f32,
    width: f32,
}

impl Place {
    fn height(self) -> f32 {
        (self.width - 2.0 * EDGE) * HIGH + EDGE + self.foot()
    }

    /// The paper under the picture, where the name is
    fn foot(self) -> f32 {
        self.width * 0.13 + 17.0
    }

    fn bounds(self) -> Rectangle {
        let corner = Point::new(self.x - self.width / 2.0, self.y);
        Rectangle::new(corner, Size::new(self.width, self.height()))
    }
}

#[derive(Default)]
struct Hanging {
    now: Option<Instant>,
    /// Which photo it is, how big it has become, and when it was last touched
    photos: Vec<(Option<String>, f32, Option<Instant>)>,
    pointed: Option<usize>,
    drawn: Cache,
    key: RefCell<String>,
}

const SWING: f32 = 1.6;

impl Rope<'_> {
    fn photos(&self, width: f32) -> Vec<Photo> {
        let menu = if self.app.horizon().is_some() { "Main menu" } else { "Lobby" };
        shown(self.app, room(width))
            .into_iter()
            .map(|at| {
                let world = at.map(|at| &self.app.worlds[at]);
                let pick = world.map(|world| world.folder.clone());
                Photo {
                    picture: art::photo(pick.as_deref()),
                    name: world.map_or_else(|| menu.to_owned(), |world| world.name.clone()),
                    chosen: self.app.picked().map(|world| &world.folder) == pick.as_ref(),
                    pick,
                }
            })
            .collect()
    }

    fn places(&self, state: &Hanging, photos: &[Photo], width: f32) -> Vec<Place> {
        let sizes = photos.iter().enumerate().map(|(at, photo)| {
            let goal = f32::from(u8::from(photo.chosen));
            let big = state.photos.get(at).filter(|(pick, ..)| *pick == photo.pick);
            SMALL + (BIG - SMALL) * big.map_or(goal, |(_, big, _)| *big)
        });
        let sizes: Vec<f32> = sizes.collect();
        let all = sizes.iter().sum::<f32>() + GAP * (sizes.len().max(1) - 1) as f32;
        let mut x = start(width) + (width - 28.0 - start(width) - all).max(0.0) / 2.0;
        sizes
            .into_iter()
            .map(|size| {
                let mid = x + size / 2.0;
                x += size + GAP;
                Place { x: mid, y: rope(width, mid) + 9.0, width: size }
            })
            .collect()
    }
}

impl canvas::Program<Message> for Rope<'_> {
    type State = Hanging;

    fn update(
        &self,
        state: &mut Hanging,
        event: &Event,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> Option<Action<Message>> {
        let photos = self.photos(bounds.width);
        match event {
            Event::Window(window::Event::RedrawRequested(now)) => {
                let past = state.now.map_or(0.0, |last| {
                    now.saturating_duration_since(last).as_secs_f32().min(0.05)
                });
                let old = std::mem::take(&mut state.photos);
                let mut moving = false;
                for photo in &photos {
                    let goal = f32::from(u8::from(photo.chosen));
                    let was = old.iter().find(|(pick, ..)| *pick == photo.pick);
                    let (mut big, mut touched) = was.map_or((goal, None), |was| (was.1, was.2));
                    if self.c.motion {
                        // Most of the way first, and then slower
                        big += (goal - big) * (past * 11.0).min(1.0);
                    }
                    if !self.c.motion || (goal - big).abs() < 0.004 {
                        big = goal;
                    }
                    touched = touched
                        .filter(|start| now.saturating_duration_since(*start).as_secs_f32() < SWING);
                    moving |= big != goal || touched.is_some();
                    state.photos.push((photo.pick.clone(), big, touched));
                }
                state.now = moving.then_some(*now);
                if moving {
                    state.drawn.clear();
                    return Some(Action::request_redraw());
                }
                None
            }
            Event::Mouse(mouse) => {
                let at = cursor.position_in(bounds).and_then(|at| {
                    self.places(state, &photos, bounds.width)
                        .iter()
                        .position(|place| place.bounds().contains(at))
                });
                let pressed = matches!(mouse, mouse::Event::ButtonPressed(mouse::Button::Left));
                if let (true, Some(at)) = (pressed, at) {
                    return Some(Action::publish(Message::Pick(photos[at].pick.clone())).and_capture());
                }
                if at != state.pointed {
                    state.pointed = at;
                    state.drawn.clear();
                    if let Some(photo) = at.and_then(|at| state.photos.get_mut(at))
                        && self.c.motion
                        && photo.2.is_none()
                    {
                        photo.2 = Some(Instant::now());
                    }
                    return Some(Action::request_redraw());
                }
                None
            }
            _ => None,
        }
    }

    fn draw(
        &self,
        state: &Hanging,
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry> {
        let photos = self.photos(bounds.width);
        let c = self.c;
        let font = cut(iced::font::Weight::Medium);
        // Drawn again only when something about it is different
        let mut key = format!("{:?} {font:?} {:?}", c, self.app.coming.page);
        for (order, photo) in photos.iter().enumerate() {
            let seen = self.app.coming(self.app.coming.page, order + 1).1;
            key.push_str(&format!("{} {:?} {} {seen}|", photo.name, photo.pick, photo.chosen));
        }
        if *state.key.borrow() != key {
            state.key.replace(key);
            state.drawn.clear();
        }
        let drawn = state.drawn.draw(renderer, bounds.size(), |frame| {
            string(frame, c);
            for x in [0.11, 0.3] {
                let x = bounds.width * x;
                lantern(frame, c, Point::new(x, rope(bounds.width, x)));
            }
            let places = self.places(state, &photos, bounds.width);
            for (order, (photo, place)) in photos.iter().zip(places).enumerate() {
                let (c, seen) = self.app.coming(self.app.coming.page, order + 1);
                let turn = [-2.0_f32, 2.6, -2.8, 1.8][order % 4];
                let swing = state.photos.get(order).and_then(|photo| photo.2).map_or(0.0, |start| {
                    let gone = state.now.map_or(0.0, |now| now.saturating_duration_since(start).as_secs_f32());
                    3.4 * (gone * 7.0).sin() * (1.0 - gone / SWING).max(0.0).powi(2)
                });
                frame.with_save(|frame| {
                    frame.translate(Vector::new(place.x, place.y - (1.0 - seen) * 26.0));
                    frame.rotate(Radians((turn + swing).to_radians()));
                    let font = if photo.chosen { cut(iced::font::Weight::Semibold) } else { font };
                    print(frame, c, photo, place, font, state.pointed == Some(order));
                });
            }
        });
        vec![drawn]
    }

    fn mouse_interaction(&self, state: &Hanging, _: Rectangle, _: mouse::Cursor) -> mouse::Interaction {
        if state.pointed.is_some() { mouse::Interaction::Pointer } else { mouse::Interaction::None }
    }
}

/// A rectangle that turns with the frame, which the frame's own does not
fn slab(frame: &mut Frame, corner: Point, size: Size, color: Color) {
    frame.fill(&Path::rectangle(corner, size), color);
}

/// The rope itself, off both edges of the window
fn string(frame: &mut Frame, c: Colors) {
    let width = frame.width();
    // Its lowest point is halfway to the point it is drawn towards
    let line = |lower: f32| {
        Path::new(|path| {
            path.move_to(Point::new(-4.0, rope(width, 0.0) + lower));
            path.quadratic_curve_to(
                Point::new(width / 2.0, rope(width, 0.0) + 120.0 + lower),
                Point::new(width + 4.0, rope(width, width) + lower),
            );
        })
    };
    let stroke = |color, wide| Stroke::default().with_color(fade(color, c.alpha)).with_width(wide);
    frame.stroke(&line(3.0), stroke(fade(Color::BLACK, 0.28), 5.0));
    frame.stroke(&line(0.0), stroke(Color::from_rgb8(0x7D, 0x54, 0x37), 5.0));
    let twist = Stroke {
        line_cap: LineCap::Butt,
        line_dash: LineDash { segments: &[7.0, 5.0], offset: 0 },
        ..stroke(Color::from_rgb8(0xC7, 0x94, 0x68), 2.4)
    };
    frame.stroke(&line(-0.6), twist);
}

/// A lantern out of squares, as the game has them
fn lantern(frame: &mut Frame, c: Colors, at: Point) {
    const DOT: f32 = 4.0;
    let mut dots = |x: f32, y: f32, wide: f32, high: f32, color: Color| {
        let corner = Point::new(at.x + x * DOT, at.y + y * DOT);
        slab(frame, corner, Size::new(wide * DOT, high * DOT), fade(color, c.alpha));
    };
    let glow = Color::from_rgb8(0xFF, 0xB2, 0x4D);
    for (size, alpha) in [(9.0, 0.05), (7.0, 0.07), (5.5, 0.1)] {
        dots(-size, 9.5 - size, size * 2.0, size * 2.0, fade(glow, alpha));
    }
    let iron = Color::from_rgb8(0x39, 0x42, 0x4C);
    let light = Color::from_rgb8(0x5E, 0x6A, 0x76);
    dots(-0.5, 0.0, 1.0, 4.0, light);
    dots(-0.5, 1.0, 1.0, 1.0, iron);
    dots(-2.0, 4.0, 4.0, 2.0, iron);
    dots(-2.0, 4.0, 4.0, 1.0, light);
    dots(-3.0, 6.0, 6.0, 7.0, iron);
    dots(-2.0, 7.0, 4.0, 5.0, glow);
    dots(-1.0, 8.0, 2.0, 3.0, Color::from_rgb8(0xFF, 0xE9, 0xA8));
    dots(-3.0, 12.0, 6.0, 1.0, light);
}

/// One photo, hanging from the clip at the frame's origin
fn print(frame: &mut Frame, c: Colors, photo: &Photo, place: Place, font: Font, pointed: bool) {
    let (width, height, left) = (place.width, place.height(), -place.width / 2.0);
    let seen = c.alpha;
    let sheet = |grow: f32, down: f32| {
        let corner = Point::new(left - grow, down - grow);
        let size = Size::new(width + 2.0 * grow, height + 2.0 * grow);
        Path::rounded_rectangle(corner, size, c.corner(4.0 + grow).into())
    };
    for grow in [2.0, 5.0, 9.0, 14.0] {
        frame.fill(&sheet(grow, 9.0), fade(Color::BLACK, 0.07 * seen));
    }
    if photo.chosen {
        frame.fill(&sheet(4.0, 0.0), c.accent);
    } else if pointed {
        frame.fill(&sheet(3.0, 0.0), fade(Color::WHITE, 0.7 * seen));
    }
    frame.fill(&sheet(0.0, 0.0), fade(PAPER, seen));
    let inner = Size::new(width - 2.0 * EDGE, (width - 2.0 * EDGE) * HIGH);
    let picture = canvas::Image::new(photo.picture.clone())
        .opacity(if photo.chosen || pointed { seen } else { 0.88 * seen });
    // Behind a photo that is not quite there is dark, not paper
    let place_of = Rectangle::new(Point::new(left + EDGE, EDGE), inner);
    slab(frame, place_of.position(), inner, fade(Color::BLACK, seen));
    frame.draw_image(place_of, picture);

    let size = 13.0 + 3.0 * ((width - SMALL) / (BIG - SMALL));
    let most = ((width - 16.0) / (size * 0.6)) as usize;
    let mut name = photo.name.clone();
    if name.chars().count() > most {
        name = name.chars().take(most.saturating_sub(1)).collect::<String>().trim_end().to_owned() + "…";
    }
    frame.fill_text(canvas::Text {
        content: name,
        position: Point::new(0.0, height - place.foot() / 2.0),
        color: fade(Color::from_rgb8(0x4B, 0x3A, 0x33), seen),
        size: size.into(),
        line_height: LineHeight::Relative(1.2),
        font,
        align_x: Alignment::Center,
        align_y: Vertical::Center,
        shaping: Shaping::Advanced,
        ..canvas::Text::default()
    });

    let wood = Color::from_rgb8(0xC9, 0x8A, 0x5A);
    slab(frame, Point::new(-5.0, -20.0), Size::new(10.0, 27.0), fade(wood, seen));
    let dark = mix(wood, Color::BLACK, 0.2);
    slab(frame, Point::new(2.0, -20.0), Size::new(3.0, 27.0), fade(dark, seen));
    slab(frame, Point::new(-5.0, -8.0), Size::new(10.0, 2.0), fade(dark, seen));
}

/// The rope, under the bar and the page's own words
pub fn view(app: &App) -> Element<'_, Message> {
    let (c, _) = app.coming(app.coming.page, 0);
    Canvas::new(Rope { app, c }).width(Fill).height(Fill).into()
}

struct Petals {
    c: Colors,
    fall: bool,
}

struct Drift {
    last: Option<Instant>,
    gone: f32,
    /// Nobody looks at a window that is behind another one
    front: bool,
}

impl Default for Drift {
    fn default() -> Self {
        Self { last: None, gone: 0.0, front: true }
    }
}

/// Slow things need no more pictures than this
const EACH: Duration = Duration::from_millis(33);

impl canvas::Program<Message> for Petals {
    type State = Drift;

    fn update(&self, state: &mut Drift, event: &Event, _: Rectangle, _: mouse::Cursor) -> Option<Action<Message>> {
        let Event::Window(event) = event else { return None };
        match event {
            window::Event::Focused => state.front = true,
            window::Event::Unfocused => state.front = false,
            window::Event::RedrawRequested(now) => {
                let past = state.last.map_or(0.0, |last| {
                    now.saturating_duration_since(last).as_secs_f32().min(0.1)
                });
                state.last = Some(*now);
                if !(self.fall && state.front) {
                    return None;
                }
                state.gone += past;
                return Some(Action::request_redraw_at(*now + EACH));
            }
            _ => return None,
        }
        Some(Action::request_redraw())
    }

    fn draw(&self, state: &Drift, renderer: &Renderer, _: &Theme, bounds: Rectangle, _: mouse::Cursor) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        for at in 0..16u8 {
            let at = f32::from(at);
            // The same scattered numbers each time
            let some = |salt: f32| (at * 12.9898 + salt).sin().mul_add(43758.547, 0.0).rem_euclid(1.0);
            let (high, wide) = (bounds.height + 40.0, bounds.width + 40.0);
            let down = (some(1.0) * high + state.gone * (14.0 + 16.0 * some(2.0))).rem_euclid(high);
            let sway = (state.gone * (0.5 + some(3.0)) + at).sin() * 16.0;
            let across = (some(4.0) * wide + state.gone * (6.0 + 10.0 * some(5.0)) + sway).rem_euclid(wide);
            let size = 5.0 + 5.0 * some(6.0);
            frame.with_save(|frame| {
                frame.translate(Vector::new(across - 20.0, down - 20.0));
                frame.rotate(Radians(some(7.0) * 6.0 + state.gone * (some(8.0) - 0.5)));
                let ink = |color| fade(color, 0.72 * self.c.alpha);
                slab(frame, Point::ORIGIN, Size::new(size, size), ink(PETAL));
                let under = mix(PETAL, Color::from_rgb8(0xC2, 0x6A, 0x96), 0.45);
                let half = size / 2.0;
                slab(frame, Point::new(half, size), Size::new(size, half), ink(under));
            });
        }
        vec![frame.into_geometry()]
    }
}

/// Petals in front of the picture, which rest while a game needs the computer
pub fn petals(app: &App) -> Element<'_, Message> {
    let (c, _) = app.coming(app.coming.page, 0);
    let fall = c.motion && app.stage.is_none() && !app.updating;
    Canvas::new(Petals { c, fall }).width(Fill).height(Fill).into()
}

/// The middle of the photo of a world, or of the main menu, in a window this wide
#[cfg(test)]
pub fn middle(app: &App, pick: Option<&str>, width: f32) -> Option<Point> {
    let rope = Rope { app, c: app.colors() };
    let photos = rope.photos(width);
    let at = photos.iter().position(|photo| photo.pick.as_deref() == pick)?;
    Some(rope.places(&Hanging::default(), &photos, width)[at].bounds().center())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn photos_fit_beside_the_words() {
        for width in [960.0, 1280.0, 1600.0, 1920.0, 2560.0] {
            let count = room(width);
            assert!(count >= 1, "{width}");
            let wide = BIG + (count - 1) as f32 * (SMALL + GAP);
            assert!(start(width) + wide <= width - 27.0, "{width}: {count}");
        }
        assert_eq!(room(1280.0), 4);
    }
}
