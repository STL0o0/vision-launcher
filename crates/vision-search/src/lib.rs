//! How Vision's menu finds mods and options: by their words, and with [`Meaning`] on also by what
//! they mean. A port of SmartSearch (Polyfrost, GPL-3.0), which has Lucene, an ONNX runtime and
//! the same small language model do the work; here each is as much of them as a menu needs.
#![forbid(unsafe_code)]

mod index;
mod meaning;
mod model;
#[cfg(test)]
mod tests;
mod tokens;
mod words;

pub use index::Index;
pub use meaning::{MODEL_SITE, Meaning, State};
pub use model::Model;

/// Something to be found.
#[derive(Clone, Debug, Default)]
pub struct Doc {
    pub title: String,
    pub about: String,
    /// The mod it belongs to, and what that is for.
    pub module: String,
    pub module_about: String,
    /// Where it is in the menu.
    pub place: Vec<String>,
    pub tags: Vec<String>,
    /// Listed before all the others: a mod or a page.
    pub first: bool,
    /// Listed after all the others, and not learned: one of very many alike.
    pub last: bool,
}

impl Doc {
    /// Its place without "General", which says nothing.
    fn places(&self) -> Vec<&str> {
        let mut out: Vec<&str> = Vec::new();
        for place in &self.place {
            if !place.is_empty()
                && !place.eq_ignore_ascii_case("general")
                && !out.contains(&&**place)
            {
                out.push(place);
            }
        }
        out
    }

    /// What the model reads of it.
    pub fn told(&self) -> String {
        let lines = [
            self.title.clone(),
            self.places().join(", "),
            self.tags.join(", "),
            self.about.clone(),
            self.module.clone(),
            self.module_about.clone(),
        ];
        let words = |line: &String| line.split_whitespace().collect::<Vec<_>>().join(" ");
        let lines: Vec<String> = lines.iter().map(words).filter(|l| !l.is_empty()).collect();
        lines.join("\n")
    }
}

/// How much each thing counts, SmartSearch's own values unless changed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Params {
    /// The most results.
    pub results: usize,
    /// Results worth less than this part of the best one are left out.
    pub floor: f32,
    /// The most results by words, and the part of the best one they need.
    pub word_results: usize,
    pub word_floor: f32,
    pub title: f32,
    pub module: f32,
    pub place: f32,
    pub tags: f32,
    /// How much the same word in several places counts.
    pub agreement: f32,
    /// For a title that begins with what is typed.
    pub title_start: f32,
    pub exact: f32,
    /// For words next to each other and in order, and how far they may be apart.
    pub phrase: f32,
    pub phrase_slop: usize,
    /// Words this long may have a typing mistake, after as many right letters.
    pub fuzzy_length: usize,
    pub fuzzy_prefix: usize,
    /// How many words an unfinished one may stand for.
    pub endings: usize,
    /// The most results by meaning, and how alike they need to be.
    pub meaning_results: usize,
    pub meaning_least: f32,
    /// Meaning counts from `meaning_low` for a query of `meaning_from` words up to `meaning_high`
    /// for one of `meaning_to`.
    pub meaning_from: usize,
    pub meaning_to: usize,
    pub meaning_low: f32,
    pub meaning_high: f32,
}

impl Default for Params {
    fn default() -> Self {
        Self {
            results: 20,
            floor: 0.4,
            word_results: 100,
            word_floor: 0.4,
            title: 2.0,
            module: 1.0,
            place: 0.7,
            tags: 1.0,
            agreement: 0.0,
            title_start: 8.0,
            exact: 0.5,
            phrase: 3.0,
            phrase_slop: 2,
            fuzzy_length: 4,
            fuzzy_prefix: 0,
            endings: 64,
            meaning_results: 100,
            meaning_least: 0.8,
            meaning_from: 2,
            meaning_to: 6,
            meaning_low: 0.25,
            meaning_high: 2.0,
        }
    }
}
