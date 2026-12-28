//! One line of text being typed.
use crate::ui::{Event, Id};
use horizon_client_render::clipboard::Clipboard;
use vision_config::keybind::{CTRL, SHIFT};

#[derive(Clone, Debug, PartialEq)]
pub struct Edit {
    pub id: Id,
    pub text: String,
    /// Byte places in `text`; what is between them is selected.
    pub caret: usize,
    pub anchor: usize,
    /// How far the line has moved to keep the caret in view, in design pixels.
    pub shift: f32,
    /// When the caret last moved, so that it doesn't blink while typing.
    pub touched: f64,
}

/// What came of the keys.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Outcome {
    pub changed: bool,
    pub entered: bool,
    pub left: bool,
}

const MOST: usize = 4096;

impl Edit {
    pub fn new(id: Id, text: &str, now: f64) -> Self {
        Self {
            id,
            text: text.into(),
            caret: text.len(),
            anchor: 0,
            shift: 0.0,
            touched: now,
        }
    }

    pub fn selection(&self) -> std::ops::Range<usize> {
        self.caret.min(self.anchor)..self.caret.max(self.anchor)
    }

    fn before(&self, at: usize) -> usize {
        self.text[..at]
            .char_indices()
            .next_back()
            .map_or(0, |(i, _)| i)
    }
    fn after(&self, at: usize) -> usize {
        self.text[at..]
            .chars()
            .next()
            .map_or(at, |c| at + c.len_utf8())
    }
    /// The start of the word before `at`, and the end of the one after.
    fn word_before(&self, at: usize) -> usize {
        let left = self.text[..at].trim_end();
        left.char_indices()
            .rfind(|(_, c)| c.is_whitespace())
            .map_or(0, |(i, c)| i + c.len_utf8())
    }
    fn word_after(&self, at: usize) -> usize {
        let rest = &self.text[at..];
        let skipped = rest.len() - rest.trim_start().len();
        let word = &rest[skipped..];
        at + skipped + word.find(char::is_whitespace).unwrap_or(word.len())
    }

    /// Puts `new` where the selection is.
    pub fn insert(&mut self, new: &str) {
        let new: String = new.chars().filter(|c| !c.is_control()).collect();
        let range = self.selection();
        if self.text.len() - range.len() + new.len() > MOST {
            return;
        }
        self.text.replace_range(range.clone(), &new);
        self.caret = range.start + new.len();
        self.anchor = self.caret;
    }

    pub fn select_all(&mut self) {
        (self.anchor, self.caret) = (0, self.text.len());
    }

    fn go(&mut self, to: usize, keep: bool) {
        self.caret = to;
        if !keep {
            self.anchor = to;
        }
    }

    /// Answers the frame's typing and takes it out of `events`.
    pub fn answer(
        &mut self,
        events: &mut Vec<Event>,
        clipboard: &mut dyn Clipboard,
        now: f64,
    ) -> Outcome {
        let mut out = Outcome::default();
        let before = self.text.clone();
        events.retain(|event| {
            match event {
                Event::Text(c) => self.insert(c.encode_utf8(&mut [0; 4])),
                Event::Key { name, modifiers } => {
                    let shift = modifiers & SHIFT != 0;
                    let word = modifiers & CTRL != 0;
                    let selected = !self.selection().is_empty();
                    match name.trim_start_matches("key.keyboard.") {
                        "a" if word => self.select_all(),
                        "c" | "x" if word => {
                            if selected {
                                clipboard.set(&self.text[self.selection()]);
                                if name.ends_with('x') {
                                    self.insert("");
                                }
                            }
                        }
                        "v" if word => {
                            let text = clipboard.get();
                            self.insert(text.trim_end_matches(['\r', '\n']));
                        }
                        "left" if selected && !shift => self.go(self.selection().start, false),
                        "right" if selected && !shift => self.go(self.selection().end, false),
                        "left" => {
                            let to = if word {
                                self.word_before(self.caret)
                            } else {
                                self.before(self.caret)
                            };
                            self.go(to, shift);
                        }
                        "right" => {
                            let to = if word {
                                self.word_after(self.caret)
                            } else {
                                self.after(self.caret)
                            };
                            self.go(to, shift);
                        }
                        "home" | "up" => self.go(0, shift),
                        "end" | "down" => self.go(self.text.len(), shift),
                        "backspace" => {
                            if !selected {
                                self.anchor = if word {
                                    self.word_before(self.caret)
                                } else {
                                    self.before(self.caret)
                                };
                            }
                            self.insert("");
                        }
                        "delete" => {
                            if !selected {
                                self.anchor = if word {
                                    self.word_after(self.caret)
                                } else {
                                    self.after(self.caret)
                                };
                            }
                            self.insert("");
                        }
                        "enter" | "keypad.enter" => out.entered = true,
                        "escape" | "tab" => out.left = true,
                        _ => return true,
                    }
                }
                _ => return true,
            }
            self.touched = now;
            false
        });
        out.changed = self.text != before;
        out
    }
}
