//! Things made on a few other threads, asked for by name and kept once they are there.
use std::{
    collections::{HashMap, HashSet},
    sync::mpsc::{Receiver, Sender, channel},
};

/// How many are made at once.
const HANDS: usize = 4;

type Job<V> = Box<dyn FnOnce() -> Option<V> + Send>;

pub struct Shelf<V> {
    done: HashMap<String, Option<V>>,
    waiting: Vec<(String, Job<V>)>,
    busy: HashSet<String>,
    give: Sender<(String, Option<V>)>,
    take: Receiver<(String, Option<V>)>,
    most: usize,
}

impl<V: Send + 'static> Shelf<V> {
    /// Forgets what it has when that is more than `most`.
    pub fn new(most: usize) -> Self {
        let (give, take) = channel();
        Self {
            done: HashMap::new(),
            waiting: Vec::new(),
            busy: HashSet::new(),
            give,
            take,
            most,
        }
    }

    /// `name`, once it is made: `Some(None)` when that failed.
    pub fn get(&mut self, name: &str, make: impl FnOnce() -> Job<V>) -> Option<&Option<V>> {
        self.poll();
        if !self.done.contains_key(name)
            && !self.busy.contains(name)
            && !self.waiting.iter().any(|(n, _)| n == name)
        {
            self.waiting.push((name.into(), make()));
            self.start();
        }
        self.done.get(name)
    }

    fn poll(&mut self) {
        while let Ok((name, made)) = self.take.try_recv() {
            self.busy.remove(&name);
            if self.done.len() >= self.most {
                self.done.clear();
            }
            self.done.insert(name, made);
        }
        self.start();
    }

    fn start(&mut self) {
        while self.busy.len() < HANDS
            && let Some((name, make)) = (!self.waiting.is_empty()).then(|| self.waiting.remove(0))
        {
            let (give, of) = (self.give.clone(), name.clone());
            let run = move || {
                let made = make();
                _ = give.send((of, made));
            };
            let started = std::thread::Builder::new()
                .name("vision-wardrobe".into())
                .spawn(run);
            if started.is_ok() {
                self.busy.insert(name);
            }
        }
    }

    /// Nobody looks at what waits any more.
    pub fn drop_waiting(&mut self) {
        self.waiting.clear();
    }

    pub fn forget(&mut self, name: &str) {
        self.done.remove(name);
    }

    /// What failed may be tried again.
    pub fn retry(&mut self) {
        self.done.retain(|_, made| made.is_some());
    }
}
