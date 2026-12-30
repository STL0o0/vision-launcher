//! What moves. The app keeps the time of a page or a picture coming in; the widget here moves
//! single things, by itself and only while they are on their way: a still window draws nothing.
use std::time::{Duration, Instant};

use iced::advanced::widget::{Operation, Tree, Widget, tree};
use iced::advanced::{Clipboard, Layout, Renderer as _, Shell, layout, overlay, renderer};
use iced::{
    Border, Color, Element, Event, Length, Point, Rectangle, Renderer, Size, Theme,
    Transformation, Vector, mouse, window,
};

use crate::Message;
use crate::ui::{Colors, mix};

const IN: Duration = Duration::from_millis(340);
/// How much later each next one of a row of cards comes
const STEP: Duration = Duration::from_millis(45);
const LAST: u32 = 8;

fn ease(t: f32) -> f32 {
    1.0 - (1.0 - t.clamp(0.0, 1.0)).powi(3)
}

/// When something came in
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Cue {
    #[default]
    Rest,
    /// Starts with the next frame, however long that takes to come
    Armed,
    Since(Instant),
}

impl Cue {
    /// At each frame, before anything reads it
    pub fn tick(&mut self, now: Instant) {
        match *self {
            Self::Armed => *self = Self::Since(now),
            Self::Since(start) if now.saturating_duration_since(start) > IN + STEP * LAST => {
                *self = Self::Rest;
            }
            _ => {}
        }
    }

    /// From 0 to 1, how far the one at place `order` has come in
    pub fn seen(self, now: Instant, order: usize) -> f32 {
        match self {
            Self::Rest => 1.0,
            Self::Armed => 0.0,
            Self::Since(start) => {
                let wait = STEP * u32::try_from(order).unwrap_or(LAST).min(LAST);
                let gone = now.saturating_duration_since(start).saturating_sub(wait);
                ease(gone.as_secs_f32() / IN.as_secs_f32())
            }
        }
    }
}

/// A number on its way to another one
#[derive(Debug, Clone, Copy)]
struct Tween {
    from: f32,
    to: f32,
    start: Option<Instant>,
    time: Duration,
}

impl Tween {
    fn still(at: f32, millis: u64) -> Self {
        Self { from: at, to: at, start: None, time: Duration::from_millis(millis) }
    }

    fn at(&self, now: Instant) -> f32 {
        let Some(start) = self.start else {
            return self.to;
        };
        let gone = now.saturating_duration_since(start).as_secs_f32() / self.time.as_secs_f32();
        self.from + (self.to - self.from) * ease(gone)
    }

    fn go(&mut self, to: f32, now: Instant, moves: bool) {
        if self.to != to {
            self.from = self.at(now);
            self.to = to;
            self.start = moves.then_some(now);
        }
    }

    /// Whether it still moves
    fn moving(&mut self, now: Instant) -> bool {
        if self.start.is_some_and(|start| now.saturating_duration_since(start) >= self.time) {
            self.start = None;
        }
        self.start.is_some()
    }
}

enum Effect {
    /// Drawn this much lower
    Drop(f32),
    /// Comes up under the pointer
    Lift,
    /// Grows under the pointer and gives way when pressed
    Grow,
    /// A switch
    Switch(bool),
    /// A mark behind the chosen one of the content's children, or a short line under it
    Mark { at: Option<usize>, fill: Color, border: Border, line: bool },
    /// A bar that is this full
    Bar { fraction: f32, track: Color, fill: Color },
}

struct State {
    now: Instant,
    pointed: Tween,
    pressed: Tween,
    /// The switch's or the bar's place, or how far the mark is
    way: Tween,
    /// Where the mark comes from and goes to, from the content's corner
    mark: Option<(usize, Rectangle, Rectangle)>,
}

pub struct Motion<'a> {
    content: Element<'a, Message>,
    effect: Effect,
    c: Colors,
}

fn motion<'a>(c: Colors, effect: Effect, content: impl Into<Element<'a, Message>>) -> Element<'a, Message> {
    Element::new(Motion { content: content.into(), effect, c })
}

/// Slides up into its place while `seen` goes to 1
pub fn rise<'a>(c: Colors, seen: f32, content: impl Into<Element<'a, Message>>) -> Element<'a, Message> {
    motion(c, Effect::Drop((1.0 - seen) * 18.0), content)
}

/// Comes down into its place while `seen` goes to 1
pub fn fall<'a>(c: Colors, seen: f32, content: impl Into<Element<'a, Message>>) -> Element<'a, Message> {
    motion(c, Effect::Drop((seen - 1.0) * 12.0), content)
}

pub fn lift<'a>(c: Colors, content: impl Into<Element<'a, Message>>) -> Element<'a, Message> {
    motion(c, Effect::Lift, content)
}

pub fn grow<'a>(c: Colors, content: impl Into<Element<'a, Message>>) -> Element<'a, Message> {
    motion(c, Effect::Grow, content)
}

/// Draws the switch in place of `content`, which only listens
pub fn switch<'a>(c: Colors, on: bool, content: impl Into<Element<'a, Message>>) -> Element<'a, Message> {
    motion(c, Effect::Switch(on), content)
}

/// `at` counts the content's children
pub fn mark<'a>(
    c: Colors,
    at: Option<usize>,
    fill: Color,
    border: Border,
    content: impl Into<Element<'a, Message>>,
) -> Element<'a, Message> {
    motion(c, Effect::Mark { at, fill, border, line: false }, content)
}

pub fn underline<'a>(c: Colors, at: Option<usize>, content: impl Into<Element<'a, Message>>) -> Element<'a, Message> {
    let border = Border::default().rounded(c.corner(1.0));
    motion(c, Effect::Mark { at, fill: c.text, border, line: true }, content)
}

/// Draws the bar in the room that `content` takes
pub fn bar<'a>(
    c: Colors,
    fraction: f32,
    track: Color,
    fill: Color,
    content: impl Into<Element<'a, Message>>,
) -> Element<'a, Message> {
    motion(c, Effect::Bar { fraction: fraction.clamp(0.0, 1.0), track, fill }, content)
}

fn between(a: Rectangle, b: Rectangle, t: f32) -> Rectangle {
    let mid = |a: f32, b: f32| a + (b - a) * t;
    Rectangle {
        x: mid(a.x, b.x),
        y: mid(a.y, b.y),
        width: mid(a.width, b.width),
        height: mid(a.height, b.height),
    }
}

impl Motion<'_> {
    /// Where the mark belongs, from the content's corner
    fn place(&self, layout: Layout<'_>) -> Option<(usize, Rectangle)> {
        let Effect::Mark { at: Some(at), line, .. } = self.effect else {
            return None;
        };
        let corner = layout.position();
        let place = layout.children().nth(at)?.bounds() - Vector::new(corner.x, corner.y);
        let place = if line {
            Rectangle::new(
                Point::new(place.center_x() - 7.0, place.y + place.height - 8.0),
                Size::new(14.0, 2.0),
            )
        } else {
            place
        };
        Some((at, place))
    }

    /// Sends everything to where it now belongs
    fn aim(&self, state: &mut State, layout: Layout<'_>) {
        let now = state.now;
        match self.effect {
            Effect::Switch(on) => state.way.go(f32::from(u8::from(on)), now, self.c.motion),
            // A new bar starts over instead of running back
            Effect::Bar { fraction, .. } => {
                state.way.go(fraction, now, self.c.motion && fraction > state.way.to);
            }
            Effect::Mark { .. } => {
                let place = self.place(layout);
                state.mark = match (state.mark, place) {
                    (Some((was, from, to)), Some((at, place))) if was != at => {
                        let from = between(from, to, state.way.at(now));
                        state.way = Tween::still(0.0, 260);
                        state.way.go(1.0, now, self.c.motion);
                        Some((at, from, place))
                    }
                    // The window changed its size
                    (Some((at, from, to)), Some((_, place))) if to == place => Some((at, from, to)),
                    (_, place) => {
                        state.way = Tween::still(1.0, 260);
                        place.map(|(at, place)| (at, place, place))
                    }
                };
            }
            _ => {}
        }
    }
}

impl Widget<Message, Theme, Renderer> for Motion<'_> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        let way = match self.effect {
            Effect::Switch(on) => Tween::still(f32::from(u8::from(on)), 180),
            Effect::Bar { fraction, .. } => Tween::still(fraction, 300),
            _ => Tween::still(1.0, 260),
        };
        tree::State::new(State {
            now: Instant::now(),
            pointed: Tween::still(0.0, 160),
            pressed: Tween::still(0.0, 90),
            way,
            mark: None,
        })
    }

    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.content)]
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_ref(&self.content));
    }

    fn size(&self) -> Size<Length> {
        self.content.as_widget().size()
    }

    fn size_hint(&self) -> Size<Length> {
        self.content.as_widget().size_hint()
    }

    fn layout(&mut self, tree: &mut Tree, renderer: &Renderer, limits: &layout::Limits) -> layout::Node {
        self.content.as_widget_mut().layout(&mut tree.children[0], renderer, limits)
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        self.content.as_widget_mut().operate(&mut tree.children[0], layout, renderer, operation);
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        let state = tree.state.downcast_mut::<State>();
        if let Event::Window(window::Event::RedrawRequested(now)) = event {
            state.now = *now;
            self.aim(state, layout);
            let moving = [&mut state.pointed, &mut state.pressed, &mut state.way]
                .map(|tween| tween.moving(*now));
            if moving.contains(&true) {
                shell.request_redraw();
            }
        } else if self.c.motion
            && matches!(self.effect, Effect::Lift | Effect::Grow)
            && let Event::Mouse(mouse) = event
        {
            let over = cursor.is_over(layout.bounds()) && cursor.is_over(*viewport);
            let pressed = match mouse {
                mouse::Event::ButtonPressed(mouse::Button::Left) => over,
                mouse::Event::ButtonReleased(mouse::Button::Left) => false,
                _ => over && state.pressed.to > 0.0,
            };
            let goals = (f32::from(u8::from(over)), f32::from(u8::from(pressed)));
            if goals != (state.pointed.to, state.pressed.to) {
                let now = Instant::now();
                state.pointed.go(goals.0, now, true);
                state.pressed.go(goals.1, now, true);
                shell.request_redraw();
            }
        }
        self.content.as_widget_mut().update(
            &mut tree.children[0], event, layout, cursor, renderer, clipboard, shell, viewport,
        );
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &Renderer,
    ) -> mouse::Interaction {
        self.content.as_widget().mouse_interaction(&tree.children[0], layout, cursor, viewport, renderer)
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let state = tree.state.downcast_ref::<State>();
        let (now, bounds, c) = (state.now, layout.bounds(), self.c);
        let quad = |bounds, border| renderer::Quad { bounds, border, ..renderer::Quad::default() };
        let change = match self.effect {
            Effect::Switch(_) => {
                let on = state.way.at(now);
                let round = Border::default().rounded(c.dot(bounds.height / 2.0));
                let track = Border { width: 1.0, color: mix(c.border, c.accent, on), ..round };
                renderer.fill_quad(quad(bounds, track), mix(c.component, c.accent, on));
                let gap = bounds.height * 0.15;
                let size = bounds.height - 2.0 * gap;
                let knob = Rectangle::new(
                    Point::new(bounds.x + gap + (bounds.width - bounds.height) * on, bounds.y + gap),
                    Size::new(size, size),
                );
                renderer.fill_quad(quad(knob, round), mix(c.muted, c.on_accent, on));
                return;
            }
            Effect::Bar { track, fill, .. } => {
                let round = Border::default().rounded(c.dot(bounds.height / 2.0));
                renderer.fill_quad(quad(bounds, round), track);
                let full = Rectangle { width: bounds.width * state.way.at(now), ..bounds };
                if full.width > 0.0 {
                    renderer.fill_quad(quad(full, round), fill);
                }
                return;
            }
            Effect::Mark { fill, border, .. } => {
                let place = state.mark.map(|(_, from, to)| between(from, to, state.way.at(now)));
                if let Some(place) = place.or_else(|| Some(self.place(layout)?.1)) {
                    renderer.fill_quad(quad(place + Vector::new(bounds.x, bounds.y), border), fill);
                }
                Transformation::IDENTITY
            }
            Effect::Drop(by) => Transformation::translate(0.0, by),
            Effect::Lift => {
                let up = state.pointed.at(now) * 4.0 - state.pressed.at(now) * 3.0;
                Transformation::translate(0.0, -up)
            }
            Effect::Grow => {
                let scale = 1.0 + state.pointed.at(now) * 0.03 - state.pressed.at(now) * 0.05;
                let mid = bounds.center();
                Transformation::translate(mid.x, mid.y)
                    * Transformation::scale(scale)
                    * Transformation::translate(-mid.x, -mid.y)
            }
        };
        let content = self.content.as_widget();
        if change == Transformation::IDENTITY {
            content.draw(&tree.children[0], renderer, theme, style, layout, cursor, viewport);
        } else {
            let seen = *viewport * change.inverse();
            renderer.with_transformation(change, |renderer| {
                content.draw(&tree.children[0], renderer, theme, style, layout, cursor, &seen);
            });
        }
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        renderer: &Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, Message, Theme, Renderer>> {
        self.content.as_widget_mut().overlay(&mut tree.children[0], layout, renderer, viewport, translation)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn things_come_in_one_after_another_and_then_rest() {
        let start = Instant::now();
        let at = |millis| start + Duration::from_millis(millis);
        let mut cue = Cue::Armed;
        assert_eq!(cue.seen(at(9000), 0), 0.0, "waits for the first frame");
        cue.tick(start);
        assert!(cue.seen(at(100), 0) > cue.seen(at(100), 1));
        assert_eq!(cue.seen(at(340), 0), 1.0);
        cue.tick(at(400));
        assert_ne!(cue, Cue::Rest);
        assert_eq!(cue.seen(at(700), 99), 1.0, "nothing waits longer than the last");
        cue.tick(at(701));
        assert_eq!(cue, Cue::Rest);
    }

    #[test]
    fn a_number_turns_around_from_where_it_is() {
        let start = Instant::now();
        let mid = start + Duration::from_millis(50);
        let mut tween = Tween::still(0.0, 100);
        tween.go(1.0, start, true);
        let there = tween.at(mid);
        assert!(there > 0.0 && there < 1.0);
        tween.go(0.0, mid, true);
        assert_eq!(tween.at(mid), there);
        assert!(!tween.moving(mid + Duration::from_millis(100)));
        tween.go(1.0, mid, false);
        assert_eq!(tween.at(mid), 1.0);
    }
}
