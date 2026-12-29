//! Lets the menu's search find things by what they mean, not only by their words. A port of
//! SmartSearch (Polyfrost, GPL-3.0); the search itself is the crate `vision-search`.
use std::{path::Path, sync::OnceLock};
use vision_config::{Category, Opt, option::Level, settings};
use vision_search::{Meaning, Params};

const TUNE: &str = "tune";

fn part(option: Opt, group: &'static str) -> Opt {
    option.at("Advanced", group).needs(TUNE)
}

settings! {
    pub struct SmartSearch in SMART_SEARCH = ("smart_search", "Smart Search",
        "Finds what you mean in this menu, even when you use other words than the option does.",
        Category::Utility, "enabled", icon = "search") {
        enabled: bool = false => Opt::switch("Enabled")
            .about("Uses a small language model that runs on your PC. It is fetched once from huggingface.co (23 MB). What you type never leaves your PC.")
            .keywords(&["ai", "semantic", "machine learning"]),
        hint: () = () => Opt::info(Level::Info, "The first time it needs a few minutes to read all the options. You can play meanwhile."),
        forget: () = () => Opt::button("Start over", "Forget everything").about("Reads all the options again.").needs("enabled"),
        tune: bool = false => Opt::switch("Change how results are ranked")
            .about("Off, the search uses the values below as they come. Only for when you know what you are doing.").at("Advanced", ""),
        results: f32 = 20.0 => part(Opt::slider("Most results", 5.0, 60.0).step(1.0), "Results"),
        floor: f32 = 0.4 => part(Opt::slider("Least worth", 0.0, 1.0).step(0.05), "Results")
            .about("Leaves out what is worth less than this part of the best result."),
        word_results: f32 = 100.0 => part(Opt::slider("Most by words", 10.0, 200.0).step(5.0), "Words"),
        word_floor: f32 = 0.4 => part(Opt::slider("Least worth by words", 0.0, 1.0).step(0.05), "Words"),
        title: f32 = 2.0 => part(Opt::slider("In the title", 0.0, 10.0).step(0.1), "Words"),
        module: f32 = 1.0 => part(Opt::slider("In the mod's name", 0.0, 10.0).step(0.1), "Words"),
        place: f32 = 0.7 => part(Opt::slider("In the tab or group", 0.0, 10.0).step(0.1), "Words"),
        tags: f32 = 1.0 => part(Opt::slider("In the keywords", 0.0, 10.0).step(0.1), "Words"),
        agreement: f32 = 0.0 => part(Opt::slider("In several of these", 0.0, 1.0).step(0.05), "Words")
            .about("At 0 only the best place counts."),
        title_start: f32 = 8.0 => part(Opt::slider("Start of the title", 0.0, 20.0).step(0.5), "Words")
            .about("For titles that begin with what you typed."),
        exact: f32 = 0.5 => part(Opt::slider("The exact word", 0.0, 10.0).step(0.1), "Words")
            .about("On top of what it gets as an almost right one."),
        phrase: f32 = 3.0 => part(Opt::slider("Words in order", 0.0, 10.0).step(0.1), "Words"),
        phrase_slop: f32 = 2.0 => part(Opt::slider("Words between them", 0.0, 10.0).step(1.0), "Words"),
        fuzzy_length: f32 = 4.0 => part(Opt::slider("Typing mistakes from", 1.0, 10.0).step(1.0).unit(" letters"), "Words"),
        fuzzy_prefix: f32 = 0.0 => part(Opt::slider("Right letters first", 0.0, 5.0).step(1.0), "Words")
            .about("How many letters come before one that may be wrong."),
        endings: f32 = 64.0 => part(Opt::slider("Endings of the last word", 1.0, 256.0).step(1.0), "Words")
            .about("How many words an unfinished one may stand for."),
        meaning_results: f32 = 100.0 => part(Opt::slider("Most by meaning", 10.0, 200.0).step(5.0), "Meaning"),
        meaning_least: f32 = 0.8 => part(Opt::slider("How alike at least", 0.5, 1.0).step(0.01), "Meaning"),
        meaning_from: f32 = 2.0 => part(Opt::slider("A short search has", 1.0, 10.0).step(1.0).unit(" words"), "Meaning"),
        meaning_to: f32 = 6.0 => part(Opt::slider("A long search has", 1.0, 20.0).step(1.0).unit(" words"), "Meaning"),
        meaning_low: f32 = 0.25 => part(Opt::slider("Counts in a short search", 0.0, 5.0).step(0.05), "Meaning"),
        meaning_high: f32 = 2.0 => part(Opt::slider("Counts in a long search", 0.0, 5.0).step(0.05), "Meaning"),
    }
}

/// How the search ranks now.
pub fn params() -> Params {
    let set = SMART_SEARCH.get();
    if !set.enabled || !set.tune {
        return Params::default();
    }
    set.params()
}

impl SmartSearch {
    fn params(&self) -> Params {
        Params {
            results: self.results as usize,
            floor: self.floor,
            word_results: self.word_results as usize,
            word_floor: self.word_floor,
            title: self.title,
            module: self.module,
            place: self.place,
            tags: self.tags,
            agreement: self.agreement,
            title_start: self.title_start,
            exact: self.exact,
            phrase: self.phrase,
            phrase_slop: self.phrase_slop as usize,
            fuzzy_length: self.fuzzy_length as usize,
            fuzzy_prefix: self.fuzzy_prefix as usize,
            endings: self.endings as usize,
            meaning_results: self.meaning_results as usize,
            meaning_least: self.meaning_least,
            meaning_from: self.meaning_from as usize,
            meaning_to: self.meaning_to as usize,
            meaning_low: self.meaning_low,
            meaning_high: self.meaning_high,
        }
    }
}

/// The model, which does nothing while the mod is off.
pub fn meaning() -> &'static Meaning {
    static MEANING: OnceLock<Meaning> = OnceLock::new();
    MEANING.get_or_init(Meaning::default)
}

/// Turns the model on and off with the mod. Its files are in Vision's folder, for all profiles.
pub fn frame(root: &Path) {
    meaning().set(SMART_SEARCH.get().enabled, || root.join("search"));
}

pub(crate) fn press(key: &str) -> bool {
    if key == "forget" {
        meaning().forget();
    }
    key == "forget"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_options_begin_as_the_search_does() {
        assert_eq!(SmartSearch::default().params(), Params::default());
    }
}
