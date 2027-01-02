//! Brings packs and settings over from other launchers. The other launcher's files are only ever
//! read, and whatever is replaced here is kept in a folder of its own first.
use std::collections::HashMap;
use std::path::{Path, PathBuf};

use crate::{EngineError, EngineResult};

/// A game folder of another launcher
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Source {
    pub launcher: String,
    pub name: String,
    pub folder: PathBuf,
}

impl std::fmt::Display for Source {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.name.is_empty() { f.write_str(&self.launcher) } else { write!(f, "{}: {}", self.launcher, self.name) }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Kind {
    Packs,
    Shaders,
    Servers,
    Settings,
}

impl Kind {
    pub const ALL: [Self; 4] = [Self::Packs, Self::Shaders, Self::Servers, Self::Settings];

    pub fn label(self) -> &'static str {
        match self {
            Self::Packs => "Resource packs",
            Self::Shaders => "Shader packs",
            Self::Servers => "Server list",
            Self::Settings => "Controls and video settings",
        }
    }

    /// Where the game keeps them
    fn place(self) -> &'static str {
        match self {
            Self::Packs => "resourcepacks",
            Self::Shaders => "shaderpacks",
            Self::Servers => "servers.dat",
            Self::Settings => "options.txt",
        }
    }
}

/// Something that can be brought over
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    pub kind: Kind,
    pub name: String,
    pub from: PathBuf,
    pub bytes: u64,
    /// Something of that name is here already
    pub here: bool,
}

/// What happens to what is here already
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Conflict {
    /// The one from the other launcher is left out
    KeepMine,
    /// It gets another name
    #[default]
    KeepBoth,
    /// Mine goes into the backup
    Replace,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Done {
    pub brought: usize,
    pub left_out: usize,
    /// Where what was replaced is now
    pub backup: Option<PathBuf>,
}

/// Every game folder of another launcher that has something to bring
pub fn sources() -> Vec<Source> {
    let var = |name: &str| std::env::var_os(name).map(PathBuf::from);
    let home = var("USERPROFILE").or_else(|| var("HOME")).unwrap_or_default();
    let data = if cfg!(windows) { var("APPDATA").unwrap_or_default() } else { home.join(".local/share") };
    let mut all = Vec::new();
    let game = if cfg!(windows) { data.join(".minecraft") } else { home.join(".minecraft") };
    all.push(Source { launcher: "Minecraft Launcher".to_owned(), name: String::new(), folder: game });
    for (launcher, folder) in [
        ("Prism Launcher", data.join("PrismLauncher/instances")),
        ("Prism Launcher", home.join(".var/app/org.prismlauncher.PrismLauncher/data/PrismLauncher/instances")),
        ("MultiMC", data.join("multimc/instances")),
        ("CurseForge", home.join("curseforge/minecraft/Instances")),
        ("Modrinth App", data.join("ModrinthApp/profiles")),
        ("ATLauncher", data.join("ATLauncher/instances")),
    ] {
        all.extend(instances(launcher, &folder));
    }
    all.retain(|source| has_something(&source.folder));
    all
}

fn instances(launcher: &str, folder: &Path) -> Vec<Source> {
    let entries = std::fs::read_dir(folder).into_iter().flatten().flatten();
    let mut all: Vec<Source> = entries
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()))
        .map(|entry| Source {
            launcher: launcher.to_owned(),
            name: name_of(&entry.path()).unwrap_or_else(|| entry.file_name().to_string_lossy().into_owned()),
            folder: game_in(&entry.path()),
        })
        .collect();
    all.sort_by_key(|source| source.name.to_lowercase());
    all
}

/// The name Prism and MultiMC give an instance
fn name_of(instance: &Path) -> Option<String> {
    let about = std::fs::read_to_string(instance.join("instance.cfg")).ok()?;
    let name = about.lines().find_map(|line| line.strip_prefix("name="))?;
    Some(name.trim().trim_matches('"').to_owned()).filter(|name| !name.is_empty())
}

/// Some keep the game's folder inside the instance's
fn game_in(folder: &Path) -> PathBuf {
    let inner = [".minecraft", "minecraft"].map(|name| folder.join(name));
    inner.into_iter().find(|inner| inner.is_dir()).unwrap_or_else(|| folder.to_owned())
}

fn has_something(folder: &Path) -> bool {
    !look(folder, Path::new("")).is_empty()
}

/// The folder somebody chose by hand
pub fn chosen(folder: &Path) -> EngineResult<Source> {
    let game = game_in(folder);
    if !has_something(&game) {
        let why = "There are no packs and no settings in this folder. Choose the one with \"options.txt\" or \"resourcepacks\" in it.";
        return Err(EngineError::Bring(why.to_owned()));
    }
    let name = folder.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
    Ok(Source { launcher: "Folder".to_owned(), name, folder: game })
}

/// What `from` has, seen from the game folder `to`
pub fn look(from: &Path, to: &Path) -> Vec<Item> {
    let mut all = Vec::new();
    for kind in Kind::ALL {
        let place = from.join(kind.place());
        if matches!(kind, Kind::Servers | Kind::Settings) {
            if let Ok(about) = std::fs::symlink_metadata(&place)
                && about.is_file()
            {
                let here = to.join(kind.place()).exists();
                all.push(Item { kind, name: kind.label().to_owned(), from: place, bytes: about.len(), here });
            }
            continue;
        }
        let entries = std::fs::read_dir(&place).into_iter().flatten().flatten();
        let mut packs: Vec<Item> = entries
            .filter_map(|entry| {
                let about = entry.file_type().ok()?;
                let (path, name) = (entry.path(), entry.file_name().into_string().ok()?);
                let zip = about.is_file() && name.to_lowercase().ends_with(".zip");
                // A shader pack's settings lie beside it and are none
                let unpacked = about.is_dir() && (kind == Kind::Packs && path.join("pack.mcmeta").is_file() || path.join("shaders").is_dir());
                if !zip && !unpacked {
                    return None;
                }
                let here = to.join(kind.place()).join(&name).exists();
                Some(Item { kind, name, bytes: size(&path), from: path, here })
            })
            .collect();
        packs.sort_by_key(|pack| pack.name.to_lowercase());
        all.extend(packs);
    }
    all
}

fn size(path: &Path) -> u64 {
    match std::fs::symlink_metadata(path) {
        Ok(about) if about.is_dir() => {
            std::fs::read_dir(path).into_iter().flatten().flatten().map(|entry| size(&entry.path())).sum()
        }
        Ok(about) if about.is_file() => about.len(),
        _ => 0,
    }
}

/// Brings `items` into the game folder `to`. `now` names the backup's folder
pub fn bring(items: &[Item], to: &Path, conflict: Conflict, now: &str) -> EngineResult<Done> {
    let backup = to.join("vision").join("replaced").join(now);
    let mut done = Done::default();
    for item in items {
        let place = to.join(item.kind.place());
        if item.kind == Kind::Settings {
            let mine = std::fs::read_to_string(&place).unwrap_or_default();
            let theirs = std::fs::read(&item.from)?;
            if place.exists() {
                keep(&place, &backup, item.kind, &mut done)?;
            }
            put(&place, merged(&mine, &String::from_utf8_lossy(&theirs)).as_bytes())?;
            done.brought += 1;
            continue;
        }
        let mut target = if item.kind == Kind::Servers { place } else { place.join(&item.name) };
        if target.exists() {
            match conflict {
                // There is only one list of servers
                Conflict::KeepBoth if item.kind != Kind::Servers => target = free(&target),
                Conflict::Replace => keep(&target, &backup, item.kind, &mut done)?,
                Conflict::KeepMine | Conflict::KeepBoth => {
                    done.left_out += 1;
                    continue;
                }
            }
        }
        // Under another name until all of it is there
        let part = target.with_file_name(format!(".vision-{}", target.file_name().unwrap_or_default().to_string_lossy()));
        let copied = copy(&item.from, &part).and_then(|()| std::fs::rename(&part, &target));
        if let Err(error) = copied {
            let _ = if part.is_dir() { std::fs::remove_dir_all(&part) } else { std::fs::remove_file(&part) };
            return Err(error.into());
        }
        done.brought += 1;
    }
    Ok(done)
}

/// Moves `what` into the backup
fn keep(what: &Path, backup: &Path, kind: Kind, done: &mut Done) -> std::io::Result<()> {
    let folder = match kind {
        Kind::Packs | Kind::Shaders => backup.join(kind.place()),
        Kind::Servers | Kind::Settings => backup.to_owned(),
    };
    std::fs::create_dir_all(&folder)?;
    std::fs::rename(what, free(&folder.join(what.file_name().unwrap_or_default())))?;
    done.backup = Some(backup.to_owned());
    Ok(())
}

fn put(place: &Path, bytes: &[u8]) -> std::io::Result<()> {
    std::fs::create_dir_all(place.parent().unwrap_or(place))?;
    std::fs::write(place, bytes)
}

/// `path`, or the first name after it that is free: "Pack (2).zip"
fn free(path: &Path) -> PathBuf {
    let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let (stem, end) = match name.rsplit_once('.') {
        Some((stem, end)) if !path.is_dir() => (stem.to_owned(), format!(".{end}")),
        _ => (name, String::new()),
    };
    let mut others = (2..).map(|n| path.with_file_name(format!("{stem} ({n}){end}")));
    if path.exists() { others.find(|other| !other.exists()).unwrap_or_else(|| path.to_owned()) } else { path.to_owned() }
}

/// Copies a file or a folder. What is only a link to somewhere else stays out
fn copy(from: &Path, to: &Path) -> std::io::Result<()> {
    if let Some(folder) = to.parent() {
        std::fs::create_dir_all(folder)?;
    }
    let about = std::fs::symlink_metadata(from)?;
    if about.is_file() {
        return std::fs::copy(from, to).map(|_| ());
    }
    if !about.is_dir() {
        return Ok(());
    }
    std::fs::create_dir_all(to)?;
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        copy(&entry.path(), &to.join(entry.file_name()))?;
    }
    Ok(())
}

/// What belongs to this computer, this version or the packs that are on
const STAYS: [&str; 12] = [
    "version", "resourcePacks", "incompatibleResourcePacks", "lastServer", "fullscreenResolution", "overrideWidth",
    "overrideHeight", "preferredGraphicsBackend", "glDebugVerbosity", "skipMultiplayerWarning", "joinedFirstServer",
    "tutorialStep",
];

/// `mine` with the values of `theirs`, for everything this game knows. Without one here yet all
/// of theirs is taken: the game leaves out what it doesn't know
fn merged(mine: &str, theirs: &str) -> String {
    let theirs: HashMap<&str, &str> = theirs.lines().filter_map(|line| line.split_once(':')).collect();
    let takes = |key: &str| !STAYS.contains(&key);
    if mine.trim().is_empty() {
        let mut all: Vec<String> =
            theirs.iter().filter(|(key, _)| takes(key)).map(|(key, value)| format!("{key}:{value}\n")).collect();
        all.sort();
        return all.concat();
    }
    let line = |line: &str| match line.split_once(':') {
        Some((key, _)) if takes(key) && theirs.contains_key(key) => format!("{key}:{}\n", theirs[key]),
        _ => format!("{line}\n"),
    };
    mine.lines().map(line).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(path: PathBuf, text: &str) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    fn read(path: impl AsRef<Path>) -> String {
        std::fs::read_to_string(path).unwrap()
    }

    #[test]
    fn packs_and_settings_come_over_and_nothing_is_lost() {
        let root = std::env::temp_dir().join(format!("vision-bring-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let (theirs, mine) = (root.join("instance/.minecraft"), root.join("mine"));
        write(root.join("instance/instance.cfg"), "[General]\nname=My pack\n");
        write(theirs.join("resourcepacks/Same.zip"), "theirs");
        write(theirs.join("resourcepacks/Folder/pack.mcmeta"), "{}");
        write(theirs.join("resourcepacks/Folder/assets/a.png"), "a");
        write(theirs.join("resourcepacks/notes.txt"), "no pack");
        write(theirs.join("shaderpacks/Glow.zip"), "glow");
        write(theirs.join("shaderpacks/Glow.zip.txt"), "its settings");
        write(theirs.join("options.txt"), "version:3000\nfov:0.5\nkey_key.jump:key.keyboard.j\nold:1\nresourcePacks:[\"x\"]\n");
        write(mine.join("resourcepacks/Same.zip"), "mine");
        write(mine.join("options.txt"), "version:5141\nfov:0.0\nkey_key.jump:key.keyboard.space\nresourcePacks:[]\n");

        let found = instances("Prism Launcher", &root);
        assert!(found.iter().any(|source| source.to_string() == "Prism Launcher: My pack" && source.folder == theirs));
        assert!(chosen(&root.join("instance")).is_ok() && chosen(&root).is_err());

        let items = look(&theirs, &mine);
        let names: Vec<(&str, bool)> = items.iter().map(|item| (item.name.as_str(), item.here)).collect();
        assert_eq!(names, [("Folder", false), ("Same.zip", true), ("Glow.zip", false), ("Controls and video settings", true)]);

        let done = bring(&items, &mine, Conflict::KeepBoth, "first").unwrap();
        assert_eq!((done.brought, done.left_out), (4, 0));
        assert_eq!(read(mine.join("resourcepacks/Same.zip")), "mine");
        assert_eq!(read(mine.join("resourcepacks/Same (2).zip")), "theirs");
        assert_eq!(read(mine.join("resourcepacks/Folder/assets/a.png")), "a");
        assert_eq!(read(mine.join("options.txt")), "version:5141\nfov:0.5\nkey_key.jump:key.keyboard.j\nresourcePacks:[]\n");
        assert!(read(done.backup.unwrap().join("options.txt")).contains("fov:0.0"));

        let same: Vec<Item> = look(&theirs, &mine).into_iter().filter(|item| item.name == "Same.zip").collect();
        let done = bring(&same, &mine, Conflict::KeepMine, "second").unwrap();
        assert_eq!((done.brought, done.left_out, done.backup), (0, 1, None));
        let done = bring(&same, &mine, Conflict::Replace, "third").unwrap();
        assert_eq!(read(mine.join("resourcepacks/Same.zip")), "theirs");
        assert_eq!(read(done.backup.unwrap().join("resourcepacks/Same.zip")), "mine");

        // The other launcher's are as they were
        assert_eq!(read(theirs.join("resourcepacks/Same.zip")), "theirs");
        assert!(read(theirs.join("options.txt")).starts_with("version:3000\n"));
        std::fs::remove_dir_all(&root).unwrap();
    }
}
