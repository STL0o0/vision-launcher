//! What the player did since the last frame, told a frame at a time.
use vision_hub::{Event, Mouse};

type Point = (f32, f32);

#[derive(Clone, Debug, PartialEq)]
enum Item {
    /// The mouse is here. `true`: it moved here with a click still waiting to be told.
    At(Point, bool),
    Event(Event),
}

/// Events in the order they came. A frame is told of a click where it happened, however far the
/// mouse went since, and of a press and its release, or of a whole drag, in frames of their own:
/// together they would close the popup the click opened, and move nothing.
#[derive(Debug, Default)]
pub(crate) struct Heard(Vec<Item>);

impl Heard {
    pub fn clear(&mut self) {
        self.0.clear();
    }
    pub fn push(&mut self, event: Event) {
        self.0.push(Item::Event(event));
    }
    pub fn extend(&mut self, events: impl IntoIterator<Item = Event>) {
        self.0.extend(events.into_iter().map(Item::Event));
    }
    /// A button went down or up at `at`.
    pub fn button(&mut self, event: Event, at: Option<Point>) {
        let last = self.0.iter().rev().find_map(|item| match item {
            Item::At(at, _) => Some(*at),
            Item::Event(_) => None,
        });
        if let Some(at) = at.filter(|at| last != Some(*at)) {
            self.0.push(Item::At(at, false));
        }
        self.push(event);
    }
    pub fn moved(&mut self, to: Point) {
        let press = |item: &Item| matches!(item, Item::Event(Event::Press(_)));
        if let Some(Item::At(at, true)) = self.0.last_mut() {
            *at = to;
        } else if self.0.iter().any(press) {
            self.0.push(Item::At(to, true));
        }
    }

    /// What the next frame hears, and where the mouse is in it when that isn't where it is now:
    /// in GUI pixels, `gui` of the window's each, which it is told in.
    pub fn frame(&mut self, gui: f32) -> (Vec<Event>, Option<Point>) {
        let (mut at, mut on_its_way) = (None, false);
        let mut pressed: Vec<Mouse> = Vec::new();
        let mut buttons = false;
        let end = self.0.iter().position(|item| {
            match item {
                Item::At(..) if buttons => return true,
                Item::At(point, moved) => (at, on_its_way) = (Some(*point), *moved),
                Item::Event(Event::Press(button)) => {
                    pressed.push(*button);
                    buttons = true;
                }
                Item::Event(Event::Release(button)) => {
                    if on_its_way || pressed.contains(button) {
                        return true;
                    }
                    buttons = true;
                }
                Item::Event(_) => {}
            }
            false
        });
        let mut later = self.0.split_off(end.unwrap_or(self.0.len()));
        // What waits happened where the mouse was, too.
        if let (Some(point), Some(Item::Event(_))) = (at, later.first()) {
            later.insert(0, Item::At(point, false));
        }
        let told = std::mem::replace(&mut self.0, later);
        let event = |item| match item {
            Item::Event(event) => Some(event),
            Item::At(..) => None,
        };
        let at = at.map(|(x, y)| (x / gui, y / gui));
        (told.into_iter().filter_map(event).collect(), at)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Mouse::{Left, Right};

    fn told(heard: &mut Heard) -> Vec<(Vec<Event>, Option<Point>)> {
        std::iter::from_fn(|| (!heard.0.is_empty()).then(|| heard.frame(1.0))).collect()
    }

    #[test]
    fn a_click_within_one_frame_is_heard_in_two() {
        let (down, up) = (Event::Press(Left), Event::Release(Left));
        let mut heard = Heard::default();
        for event in [&Event::Release(Right), &down, &up, &down, &up] {
            heard.button(event.clone(), Some((1.0, 2.0)));
        }
        let at = Some((1.0, 2.0));
        let first = vec![Event::Release(Right), down.clone()];
        assert_eq!(
            told(&mut heard),
            [
                (first, at),
                (vec![up.clone(), down.clone()], at),
                (vec![up], at)
            ]
        );
        assert_eq!(heard.frame(1.0), (vec![], None));
        heard.button(down.clone(), Some((400.0, 80.0)));
        let (_, at) = heard.frame(4.0);
        assert_eq!(at, Some((100.0, 20.0)), "where the menus have it");
    }

    #[test]
    fn a_drag_within_one_frame_still_drags() {
        let mut heard = Heard::default();
        heard.moved((9.0, 9.0));
        assert!(heard.0.is_empty(), "the frame knows where the mouse is");
        heard.button(Event::Press(Left), Some((1.0, 1.0)));
        heard.moved((5.0, 5.0));
        heard.moved((8.0, 1.0));
        heard.button(Event::Release(Left), Some((8.0, 1.0)));
        heard.push(Event::Text('a'));
        assert_eq!(
            told(&mut heard),
            [
                (vec![Event::Press(Left)], Some((1.0, 1.0))),
                (vec![], Some((8.0, 1.0))),
                (
                    vec![Event::Release(Left), Event::Text('a')],
                    Some((8.0, 1.0))
                ),
            ]
        );
    }

    #[test]
    fn clicks_in_two_places_are_two_frames() {
        let mut heard = Heard::default();
        heard.button(Event::Press(Left), Some((1.0, 1.0)));
        heard.button(Event::Press(Right), Some((2.0, 1.0)));
        heard.push(Event::Scroll(1.0));
        assert_eq!(
            told(&mut heard),
            [
                (vec![Event::Press(Left)], Some((1.0, 1.0))),
                (
                    vec![Event::Press(Right), Event::Scroll(1.0)],
                    Some((2.0, 1.0))
                ),
            ]
        );
    }
}
