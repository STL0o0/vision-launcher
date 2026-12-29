//! Finds things by their words, ranked as Lucene does (BM25), and puts what the model finds in.
use crate::{Doc, Params, words};
use std::collections::{BTreeMap, HashMap, HashSet};

const K1: f32 = 1.2;
const B: f32 = 0.75;
/// How many misspelt words one may stand for.
const FUZZY: usize = 50;

/// One field of every document.
#[derive(Default)]
struct Field {
    /// Where each word is: the document and its positions there, in the documents' order.
    words: BTreeMap<String, Vec<(usize, Vec<usize>)>>,
    /// The words in each document.
    long: HashMap<usize, f32>,
    average: f32,
}

impl Field {
    fn add(&mut self, doc: usize, words: Vec<(String, usize)>) {
        let places: HashSet<usize> = words.iter().map(|w| w.1).collect();
        if places.is_empty() {
            return;
        }
        self.long.insert(doc, places.len() as f32);
        for (word, at) in words {
            let docs = self.words.entry(word).or_default();
            match docs.last_mut() {
                Some((d, places)) if *d == doc => {
                    if !places.contains(&at) {
                        places.push(at);
                    }
                }
                _ => docs.push((doc, vec![at])),
            }
        }
    }

    /// What a word in `n` of the documents is worth: a rare one more.
    fn rarity(&self, n: usize) -> f32 {
        let (all, n) = (self.long.len() as f32, n as f32);
        (1.0 + (all - n + 0.5) / (n + 0.5)).ln()
    }

    fn worth(&self, doc: usize, times: f32) -> f32 {
        let long = self.long.get(&doc).copied().unwrap_or(1.0);
        times / (times + K1 * (1.0 - B + B * long / self.average.max(1.0)))
    }

    /// Adds what `word` is worth in each document, `boost` times.
    fn word(&self, word: &str, of: Option<usize>, boost: f32, out: &mut HashMap<usize, f32>) {
        let Some(docs) = self.words.get(word) else {
            return;
        };
        let rarity = self.rarity(of.unwrap_or(docs.len())) * boost;
        for (doc, places) in docs {
            *out.entry(*doc).or_default() += rarity * self.worth(*doc, places.len() as f32);
        }
    }

    /// One word of the query: itself, what it may be the beginning of, and with a letter wrong.
    fn term(&self, term: &str, open: bool, set: &Params) -> HashMap<usize, f32> {
        let mut out = HashMap::new();
        let long = term.chars().count();
        let fuzzy = long >= set.fuzzy_length;
        let exact = if open || fuzzy { set.exact } else { 1.0 };
        self.word(term, None, exact, &mut out);
        if open {
            let from = self.words.range(term.to_owned()..);
            for (word, _) in from
                .take_while(|(w, _)| w.starts_with(term))
                .take(set.endings)
            {
                self.word(word, None, 1.0, &mut out);
            }
        }
        if fuzzy {
            let start: String = term.chars().take(set.fuzzy_prefix).collect();
            let mut found: Vec<(&String, f32, usize)> = Vec::new();
            for (word, docs) in &self.words {
                if word.starts_with(&start) && words::near(word, term) {
                    let short = word.chars().count().min(long) as f32;
                    let like = if word == term { 1.0 } else { 1.0 - 1.0 / short };
                    found.push((word, like, docs.len()));
                }
            }
            found.sort_by(|a, b| b.1.total_cmp(&a.1));
            found.truncate(FUZZY);
            // All as rare as the most common, or a misspelt word would beat the right one.
            let of = found.iter().map(|f| f.2).max();
            for (word, like, _) in found {
                self.word(word, of, like, &mut out);
            }
        }
        out
    }

    /// The words of a query next to each other, in order.
    fn phrase(&self, terms: &[String], slop: usize) -> HashMap<usize, f32> {
        let mut out = HashMap::new();
        let Some(all) = terms
            .iter()
            .map(|t| self.words.get(t))
            .collect::<Option<Vec<_>>>()
        else {
            return out;
        };
        let rarity: f32 = all.iter().map(|docs| self.rarity(docs.len())).sum();
        for (doc, first) in all[0] {
            let rest: Option<Vec<&Vec<usize>>> = all[1..]
                .iter()
                .map(|docs| {
                    let i = docs.binary_search_by_key(doc, |d| d.0).ok()?;
                    Some(&docs[i].1)
                })
                .collect();
            let Some(rest) = rest else { continue };
            let mut times = 0.0;
            for &start in first {
                // How far each word is from where it would be.
                let (mut low, mut high) = (0i64, 0i64);
                for (i, places) in rest.iter().enumerate() {
                    let off = |p: &usize| *p as i64 - start as i64 - (i as i64 + 1);
                    let by = places.iter().map(off).min_by_key(|o| o.abs()).unwrap_or(0);
                    (low, high) = (low.min(by), high.max(by));
                }
                let apart = (high - low) as usize;
                if apart <= slop {
                    times += 1.0 / (1.0 + apart as f32);
                }
            }
            if times > 0.0 {
                out.insert(*doc, rarity * self.worth(*doc, times));
            }
        }
        out
    }
}

/// The best of several fields, and `agreement` of the rest.
fn best(fields: &[HashMap<usize, f32>], agreement: f32, out: &mut HashMap<usize, f32>) {
    let mut most: HashMap<usize, (f32, f32)> = HashMap::new();
    for (doc, score) in fields.iter().flatten() {
        let (max, sum) = most.entry(*doc).or_default();
        *max = max.max(*score);
        *sum += score;
    }
    for (doc, (max, sum)) in most {
        *out.entry(doc).or_default() += max + (sum - max) * agreement;
    }
}

/// Everything that can be found.
#[derive(Default)]
pub struct Index {
    pub docs: Vec<Doc>,
    keys: Vec<String>,
    title: Field,
    about: Field,
    module: Field,
    place: Field,
    tags: Field,
    title_joins: Field,
    module_joins: Field,
}

impl Index {
    pub fn new(docs: Vec<Doc>) -> Self {
        let mut index = Self::default();
        for (i, doc) in docs.iter().enumerate() {
            index.keys.push(words::key(&doc.title));
            index.title.add(i, words::cut(&doc.title));
            index.title_joins.add(i, words::joins(&doc.title));
            index.about.add(i, words::cut(&doc.about));
            index.module.add(i, words::cut(&doc.module));
            index.module_joins.add(i, words::joins(&doc.module));
            index.place.add(i, words::cut(&doc.places().join(" ")));
            index.tags.add(i, words::cut(&doc.tags.join(" ")));
        }
        for field in [
            &mut index.title,
            &mut index.about,
            &mut index.module,
            &mut index.place,
            &mut index.tags,
            &mut index.title_joins,
            &mut index.module_joins,
        ] {
            field.average = field.long.values().sum::<f32>() / field.long.len().max(1) as f32;
        }
        index.docs = docs;
        index
    }

    /// The documents that have the words of `query`, with their scores.
    fn by_words(&self, query: &str, set: &Params) -> HashMap<usize, f32> {
        let mut out = HashMap::new();
        let (terms, open) = words::query(query);
        if terms.is_empty() {
            return out;
        }
        let fields = [
            (&self.title, set.title),
            (&self.about, 1.0),
            (&self.module, set.module),
            (&self.place, set.place),
            (&self.tags, set.tags),
            (&self.title_joins, set.title),
            (&self.module_joins, set.module),
        ];
        let boosted = |mut scores: HashMap<usize, f32>, boost: f32| {
            scores.values_mut().for_each(|s| *s *= boost);
            scores
        };
        for (i, term) in terms.iter().enumerate() {
            let open = open && i + 1 == terms.len();
            let found = fields.map(|(field, boost)| boosted(field.term(term, open, set), boost));
            best(&found, set.agreement, &mut out);
        }
        // What only adds to a document that has one of the words.
        let mut more = HashMap::new();
        let whole = &terms[..terms.len() - usize::from(open)];
        if set.phrase > 0.0 && whole.len() > 1 {
            let found: Vec<_> = fields[..5]
                .iter()
                .map(|(f, boost)| boosted(f.phrase(whole, set.phrase_slop), boost * set.phrase))
                .collect();
            best(&found, set.agreement, &mut more);
        }
        let key = words::key(query);
        if set.title_start > 0.0 && !key.is_empty() {
            for (doc, title) in self.keys.iter().enumerate() {
                if title.starts_with(&key) {
                    *more.entry(doc).or_default() += set.title_start;
                }
            }
        }
        for (doc, score) in more {
            if let Some(own) = out.get_mut(&doc) {
                *own += score;
            }
        }
        out
    }

    /// The numbers of the documents that answer `query`, the best first: those that come first,
    /// then the others. `like` is how alike in meaning each is to the query, from 0 to 1, when the
    /// model knows.
    pub fn rank(&self, query: &str, set: &Params, like: Option<&[f32]>) -> Vec<usize> {
        if query.trim().is_empty() {
            return Vec::new();
        }
        let words = self.by_words(query, set);
        let mut out = Vec::new();
        for first in [true, false] {
            let wanted = |doc: usize| self.docs[doc].first == first;
            let mut found: Vec<(usize, f32)> = words
                .iter()
                .filter(|(doc, _)| wanted(**doc))
                .map(|(doc, score)| (*doc, *score))
                .collect();
            sort(&mut found);
            found.truncate(set.word_results);
            cut_off(&mut found, set.word_floor);
            let mut alike: Vec<(usize, f32)> = like
                .into_iter()
                .flatten()
                .enumerate()
                .filter(|(doc, score)| wanted(*doc) && **score >= set.meaning_least)
                .map(|(doc, score)| (doc, *score))
                .collect();
            sort(&mut alike);
            alike.truncate(set.meaning_results);
            let mut both: HashMap<usize, f32> = HashMap::new();
            for (arm, weight, zero) in [
                (&found, 1.0, 0.0),
                (&alike, meaning_weight(query, set), set.meaning_least),
            ] {
                let span = arm.first().map_or(0.0, |a| a.1) - zero;
                for (doc, score) in arm {
                    let part = if span <= 1e-6 {
                        1.0
                    } else {
                        (score - zero) / span
                    };
                    *both.entry(*doc).or_default() += weight * part.max(0.0);
                }
            }
            let mut both: Vec<(usize, f32)> = both.into_iter().collect();
            sort(&mut both);
            both.truncate(set.results);
            cut_off(&mut both, set.floor);
            both.sort_by_key(|(doc, _)| self.docs[*doc].last);
            out.extend(both.into_iter().map(|(doc, _)| doc));
        }
        out
    }
}

/// The best first, and what is worth the same in the documents' order.
fn sort(found: &mut [(usize, f32)]) {
    found.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
}

fn cut_off(found: &mut Vec<(usize, f32)>, floor: f32) {
    let least = found.first().map_or(0.0, |f| f.1) * floor;
    found.retain(|f| f.1 >= least);
}

/// A long query is a sentence, where the meaning says more than the words.
fn meaning_weight(query: &str, set: &Params) -> f32 {
    let split = |c: char| c.is_whitespace() || matches!(c, '_' | '-' | '.');
    let words = query.trim().split(split).filter(|w| !w.is_empty()).count() as f32;
    let (from, to) = (set.meaning_from as f32, set.meaning_to as f32);
    let ramp = ((words - from) / (to - from).max(1.0)).clamp(0.0, 1.0);
    set.meaning_low + ramp * (set.meaning_high - set.meaning_low)
}
