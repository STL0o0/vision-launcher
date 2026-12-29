//! The Slow Mod Finder in the running game: it switches the mods the way
//! `vision_mods::slow::Finder` asks and puts everything back.
use crate::Vision;
use std::{fs, path::PathBuf};
use vision_config::{Category, Module, Value};
use vision_mods::slow::{Conclusion, Finder, Next, SLOW_MODS};

/// What can be switched: a mod by its own switch, or the player's HUD widgets as one.
enum Candidate {
    Mod(&'static dyn Module, &'static str),
    Huds,
}

pub(crate) struct Slow {
    finder: Finder,
    candidates: Vec<Candidate>,
    said: String,
}

/// What the game has to say for it.
#[derive(Debug, PartialEq, Eq)]
pub enum SlowSays {
    /// Above the hotbar while it runs.
    Progress(String),
    /// Once, in the chat.
    Result(String),
}

impl Vision {
    fn slow_report(&self) -> PathBuf {
        self.root.join("slow-mods.txt")
    }

    /// Does what the mod's page asks for. Whether it was one of its buttons, and a file to show.
    pub(crate) fn slow_button(&mut self, module: &str, key: &str) -> (bool, Option<PathBuf>) {
        match (module, key) {
            ("slow_mods", "start") => {
                self.slow_start();
                (true, None)
            }
            ("slow_mods", "report") => {
                let file = self.slow_report();
                if file.is_file() {
                    return (true, Some(file));
                }
                self.tell("Slow Mod Finder", "There is no report yet.");
                (true, None)
            }
            _ => (false, None),
        }
    }

    fn slow_start(&mut self) {
        if !self.in_world {
            return self.tell(
                "Slow Mod Finder",
                "Join a world first and stand still there.",
            );
        }
        let mut candidates = Vec::new();
        let mut names = Vec::new();
        for module in &self.modules {
            let about = module.about();
            // What makes the game faster stays on, as in the packs PolyDebug looks at.
            if let Some(toggle) = about.toggle
                && module.enabled()
                && about.category != Category::Performance
            {
                candidates.push(Candidate::Mod(*module, toggle));
                names.push(about.name.to_owned());
            }
        }
        if crate::has_huds() && !self.play.hidden {
            candidates.push(Candidate::Huds);
            names.push("Your HUD widgets".into());
        }
        if names.is_empty() {
            return self.tell("Slow Mod Finder", "No mod is on that could be slow.");
        }
        self.close();
        self.closes = true;
        // The mods' files stay as they are, so a crash can't leave the mods off.
        self.store.hold(true);
        let finder = Finder::new(names, (*SLOW_MODS.get()).clone(), self.now());
        let slow = Slow {
            finder,
            candidates,
            said: String::new(),
        };
        self.slow_switch(&slow, |on, at| on[at]);
        self.slow = Some(slow);
    }

    fn slow_switch(&mut self, slow: &Slow, on: impl Fn(&[bool], usize) -> bool) {
        for (at, candidate) in slow.candidates.iter().enumerate() {
            let on = on(slow.finder.on(), at);
            match candidate {
                Candidate::Mod(module, toggle) => {
                    if module.enabled() != on {
                        module.set(toggle, Value::Bool(on));
                    }
                }
                Candidate::Huds => self.play.muted = !on,
            }
        }
    }

    /// A frame reached the screen.
    pub(crate) fn slow_frame(&mut self) {
        let now = self.now();
        let Some(mut slow) = self.slow.take() else {
            return;
        };
        if self.is_open() || self.menus.shown().is_some() || !self.in_world {
            self.slow_end(&slow);
            return self.tell("Slow Mod Finder", "It stopped. Your mods are as they were.");
        }
        match slow.finder.frame(now) {
            Next::Go => {}
            Next::Switch => self.slow_switch(&slow, |on, at| on[at]),
            Next::Done => return self.slow_done(&slow),
        }
        let said = slow.finder.says();
        if slow.said != said {
            self.slow_says = Some(SlowSays::Progress(said.clone()));
            slow.said = said;
        }
        self.slow = Some(slow);
    }

    fn slow_done(&mut self, slow: &Slow) {
        self.slow_end(slow);
        let file = self.slow_report();
        if let Err(error) = fs::write(&file, slow.finder.report()) {
            log::warn!("Vision: {} could not be saved: {error}", file.display());
        }
        let mut text = slow.finder.headline();
        if slow.finder.conclusion() == Some(Conclusion::Found) {
            text.push_str(" Try playing without.");
        }
        self.tell("Slow Mod Finder", &text);
        self.slow_says = Some(SlowSays::Result(text));
    }

    /// Everything as it was before.
    fn slow_end(&mut self, slow: &Slow) {
        self.slow_switch(slow, |_, _| true);
        self.store.hold(false);
    }

    /// What it has to say since the last call.
    pub fn take_slow_says(&mut self) -> Option<SlowSays> {
        self.slow_says.take()
    }
}
