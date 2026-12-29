//! A volume for every single sound. A port of SoundTweaks (Polyfrost, GPL-3.0).
use horizon_client_render::sound_engine::OwnVolumes;
use std::{
    cmp::Ordering as Order,
    collections::HashMap,
    sync::{
        Arc, LazyLock, Mutex, MutexGuard, RwLock,
        atomic::{AtomicBool, Ordering},
    },
};
use vision_config::{Category, Opt, option::Range, settings};

/// A sound's volume when nothing is set.
pub const FULL: f64 = 100.0;

/// What a sound's volume can be, in percent.
pub fn range() -> Range {
    Range {
        unit: "%",
        ..Range::new(0.0, 200.0)
    }
}

settings! {
    pub struct Sounds in SOUNDS = ("sounds", "Sound Volumes",
        "Gives every single sound a volume of its own, up to 200%.",
        Category::Utility, "enabled", icon = "volume") {
        enabled: bool = false => Opt::switch("Enabled"),
        uncapped: bool = false => Opt::switch("Remove the volume cap")
            .about("Lets sounds get louder than Minecraft's own limit.").needs("enabled"),
        /// `id=percent`, for each sound that isn't at 100%.
        volumes: Vec<String> = Vec::new() => Opt::drawing("Sounds", "sounds")
            .keywords(&["volume", "mute", "quiet", "loud"]).at("General", "Sounds").needs("enabled"),
    }
}

fn lock<T>(of: &Mutex<T>) -> MutexGuard<'_, T> {
    of.lock().unwrap_or_else(|e| e.into_inner())
}

type Volumes = Arc<HashMap<String, f64>>;

/// The volumes that are set, by the sound's id.
fn set_ones() -> Volumes {
    static KEPT: Mutex<Option<(u64, Volumes)>> = Mutex::new(None);
    let mut kept = lock(&KEPT);
    let version = SOUNDS.version();
    if let Some((of, volumes)) = &*kept
        && *of == version
    {
        return volumes.clone();
    }
    let now = SOUNDS.get();
    let volumes: Volumes = Arc::new(
        now.volumes
            .iter()
            .filter_map(|line| {
                let (id, percent) = line.rsplit_once('=')?;
                let percent = percent.trim().parse::<f64>().ok()?;
                let range = range();
                (percent != FULL && percent.is_finite())
                    .then(|| (id.trim().to_owned(), range.clamp(percent)))
            })
            .collect(),
    );
    *kept = Some((version, volumes.clone()));
    volumes
}

/// The sound `id`'s volume, in percent.
pub fn volume(id: &str) -> f64 {
    set_ones().get(id).copied().unwrap_or(FULL)
}

pub fn set_volume(id: &str, percent: f64) {
    SOUNDS.change(|sounds| {
        sounds
            .volumes
            .retain(|line| line.rsplit_once('=').is_none_or(|(of, _)| of.trim() != id));
        let percent = (percent * 10.0).round() / 10.0;
        if percent != FULL {
            sounds.volumes.push(format!("{id}={percent}"));
        }
    });
}

/// What the sound engine changes; none with the mod off.
pub fn own() -> Option<Arc<OwnVolumes>> {
    type Kept = (u64, Option<Arc<OwnVolumes>>);
    static KEPT: Mutex<Option<Kept>> = Mutex::new(None);
    let version = SOUNDS.version();
    let mut kept = lock(&KEPT);
    if let Some((of, own)) = &*kept
        && *of == version
    {
        return own.clone();
    }
    let now = SOUNDS.get();
    let own = now.enabled.then(|| {
        Arc::new(OwnVolumes {
            each: set_ones()
                .iter()
                .map(|(id, percent)| (id.clone(), (percent / FULL) as f32))
                .collect(),
            uncapped: now.uncapped,
        })
    });
    *kept = Some((version, own.clone()));
    own
}

/// A sound the page lists.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Known {
    pub id: String,
    pub title: String,
    /// The tab it is under.
    pub group: String,
    /// Whose it is: Minecraft's, or a resource pack's.
    pub owner: String,
}

/// `some_words` as `Some Words`.
fn titled(words: &str) -> String {
    let words = words.split(['_', '.', ' ']).filter(|w| !w.is_empty());
    let words = words.map(|word| {
        let mut letters = word.chars();
        letters.next().map_or_else(String::new, |first| {
            first.to_uppercase().chain(letters).collect()
        })
    });
    words.collect::<Vec<_>>().join(" ")
}

fn group_of(first: &str) -> String {
    match first {
        "ambient" => "Ambient".into(),
        "block" => "Blocks".into(),
        "entity" => "Mobs & Players".into(),
        "item" => "Items".into(),
        "music_disc" | "records" => "Music Discs".into(),
        "ui" => "Menus".into(),
        first => titled(first),
    }
}

/// The list of `sounds`: each one's id and what its subtitle says, if it has one.
fn listed(sounds: impl IntoIterator<Item = (String, Option<String>)>) -> Vec<Known> {
    let mut said: HashMap<(String, String), usize> = HashMap::new();
    let mut all: Vec<(Known, Option<String>)> = sounds
        .into_iter()
        .map(|(id, subtitle)| {
            let (owner, path) = id.split_once(':').unwrap_or(("minecraft", &id));
            let (first, rest) = path.split_once('.').unwrap_or((path, path));
            let known = Known {
                title: titled(rest),
                group: group_of(first),
                owner: titled(owner),
                id: id.clone(),
            };
            if let Some(text) = &subtitle {
                *said.entry((known.group.clone(), text.clone())).or_default() += 1;
            }
            (known, subtitle)
        })
        .collect();
    // What several say in one group tells none of them apart: they keep their ids' words.
    for (known, subtitle) in &mut all {
        if let Some(text) = subtitle.take()
            && said[&(known.group.clone(), text.clone())] == 1
        {
            known.title = text;
        }
    }
    let mut all: Vec<Known> = all.into_iter().map(|(known, _)| known).collect();
    let of = |k: &Known| k.owner != "Minecraft";
    all.sort_by(|a, b| match a.group.cmp(&b.group) {
        Order::Equal => (of(a), &a.owner, &a.title, &a.id).cmp(&(of(b), &b.owner, &b.title, &b.id)),
        other => other,
    });
    all
}

static KNOWN: LazyLock<RwLock<Arc<Vec<Known>>>> = LazyLock::new(RwLock::default);
static ASKED: AtomicBool = AtomicBool::new(false);

/// Every sound there is, once the game told.
pub fn known() -> Arc<Vec<Known>> {
    KNOWN.read().unwrap_or_else(|e| e.into_inner()).clone()
}

/// The page opened: the game has to tell its sounds, which resource packs change.
pub fn ask() {
    ASKED.store(true, Ordering::Release);
}

/// Whether the sounds are asked for, once.
pub fn asked() -> bool {
    ASKED.load(Ordering::Relaxed) && ASKED.swap(false, Ordering::AcqRel)
}

/// The game's sounds: each one's id and what its subtitle says, if it has one.
pub fn tell(sounds: impl IntoIterator<Item = (String, Option<String>)>) {
    *KNOWN.write().unwrap_or_else(|e| e.into_inner()) = Arc::new(listed(sounds));
}

static PREVIEW: Mutex<Option<String>> = Mutex::new(None);

/// Asks the game to play the sound `id`, as loud as it is set.
pub fn preview(id: &str) {
    *lock(&PREVIEW) = Some(id.to_owned());
}

/// The sound to play now, once.
pub fn take_preview() -> Option<String> {
    lock(&PREVIEW).take()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_volume_is_kept_by_its_sound_and_dropped_at_full() {
        SOUNDS.change(|s| {
            s.enabled = true;
            s.volumes = vec!["nonsense".into(), "minecraft:a=900".into()];
        });
        assert_eq!(volume("minecraft:a"), 200.0);
        set_volume("minecraft:a", 25.04);
        set_volume("minecraft:b", 0.0);
        assert_eq!(volume("minecraft:a"), 25.0);
        assert_eq!(volume("minecraft:c"), FULL);
        let own_ones = own().expect("on");
        assert_eq!(own_ones.each["minecraft:b"], 0.0);
        assert_eq!(own_ones.each["minecraft:a"], 0.25);
        set_volume("minecraft:b", FULL);
        assert_eq!(SOUNDS.get().volumes.last().unwrap(), "minecraft:a=25");
        SOUNDS.change(|s| s.enabled = false);
        assert!(own().is_none());
    }

    #[test]
    fn sounds_are_named_by_what_tells_them_apart() {
        let say = |id: &str, text: Option<&str>| (id.to_owned(), text.map(str::to_owned));
        let list = listed([
            say("pack:block.horn", Some("Horn blares")),
            say("minecraft:block.stone.break", Some("Block broken")),
            say("minecraft:block.wool.break", Some("Block broken")),
            say("minecraft:block.anvil.land", Some("Anvil landed")),
            say("minecraft:music.game", None),
        ]);
        let titles: Vec<_> = list
            .iter()
            .map(|k| (&*k.group, &*k.owner, &*k.title))
            .collect();
        assert_eq!(
            titles,
            [
                ("Blocks", "Minecraft", "Anvil landed"),
                ("Blocks", "Minecraft", "Stone Break"),
                ("Blocks", "Minecraft", "Wool Break"),
                ("Blocks", "Pack", "Horn blares"),
                ("Music", "Minecraft", "Game"),
            ]
        );
    }
}
