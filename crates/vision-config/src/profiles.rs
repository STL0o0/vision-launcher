//! Profiles: several sets of settings a player switches between. The default one has no
//! name and lives in `config`; the list, favourites and icons are in `profiles.json`.
use crate::{Document, Store, store::write_json};
use serde_json::{Map, Value as Json, json};
use std::{
    collections::BTreeMap,
    fmt, fs,
    io::{self, Read, Write},
    path::{Path, PathBuf},
};

/// The most an imported profile may unpack to, and how many files it may hold.
const MAX_UNPACKED: u64 = 64 << 20;
const MAX_FILES: usize = 4096;
/// The icon of a profile that hasn't been given one.
pub const DEFAULT_ICON: &str = "profiles";

#[derive(Debug)]
pub enum Error {
    /// Why the name can't be used.
    Name(&'static str),
    Exists(String),
    Missing(String),
    /// The archive isn't a profile this can take.
    Archive(String),
    Io(io::Error),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Name(why) => f.write_str(why),
            Error::Exists(name) => write!(f, "There is already a profile called {name}"),
            Error::Missing(name) => write!(f, "There is no profile called {name}"),
            Error::Archive(why) => write!(f, "That file isn't a profile: {why}"),
            Error::Io(e) => write!(f, "{e}"),
        }
    }
}
impl std::error::Error for Error {}
impl From<io::Error> for Error {
    fn from(e: io::Error) -> Self {
        Error::Io(e)
    }
}
impl From<zip::result::ZipError> for Error {
    fn from(e: zip::result::ZipError) -> Self {
        match e {
            zip::result::ZipError::Io(e) => Error::Io(e),
            e => Error::Archive(e.to_string()),
        }
    }
}

/// What `profiles.json` keeps.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct List {
    active: String,
    favourites: Vec<String>,
    icons: BTreeMap<String, String>,
    /// Whether Minecraft's own controls are kept per profile.
    controls: bool,
}

impl List {
    pub(crate) fn active(&self) -> &str {
        &self.active
    }

    pub(crate) fn read(root: &Path) -> Self {
        let json: Json = fs::read(root.join("profiles.json"))
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        let active = json["active"].as_str().unwrap_or_default();
        let there = check_name(active).is_ok() && root.join("profiles").join(active).is_dir();
        Self {
            active: if there { active.into() } else { String::new() },
            favourites: json["favourites"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|v| v.as_str().map(Into::into))
                .collect(),
            icons: json["icons"]
                .as_object()
                .into_iter()
                .flatten()
                .filter_map(|(k, v)| Some((k.clone(), v.as_str()?.into())))
                .collect(),
            controls: json["controls"].as_bool().unwrap_or(false),
        }
    }

    fn write(&self, root: &Path) -> io::Result<()> {
        let json = json!({
            "active": self.active,
            "favourites": self.favourites,
            "icons": self.icons,
            "controls": self.controls,
        });
        let Json::Object(map) = json else {
            unreachable!("json! was given an object")
        };
        write_json(&root.join("profiles.json"), &map)
    }
}

/// A name a new profile can have on every system.
pub fn check_name(name: &str) -> Result<&str, Error> {
    let name = name.trim();
    let stem = name.split('.').next().unwrap_or(name).to_ascii_uppercase();
    let device = matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || stem.len() == 4
            && (stem.starts_with("COM") || stem.starts_with("LPT"))
            && stem.as_bytes()[3].is_ascii_digit();
    if name.is_empty() {
        Err(Error::Name("Give the profile a name"))
    } else if name.chars().count() > 48 {
        Err(Error::Name("That name is too long"))
    } else if name.starts_with('.') || name.ends_with('.') {
        Err(Error::Name("A name can't start or end with a dot"))
    } else if name.contains(|c: char| c.is_control() || r#"/\<>:"|?*$"#.contains(c)) {
        Err(Error::Name(
            r#"A name can't have / \ < > : " | ? * or $ in it"#,
        ))
    } else if device {
        Err(Error::Name("Windows keeps that name for itself"))
    } else {
        Ok(name)
    }
}

impl Store {
    /// The active profile; empty for the default one.
    pub fn profile(&self) -> &str {
        self.profiles.active()
    }

    /// Every profile, the default first and the others by name. An archive dropped in the
    /// folder is unpacked and joins them.
    pub fn profile_names(&self) -> Vec<String> {
        let folder = self.root.join("profiles");
        self.take_in_dropped(&folder);
        let mut names: Vec<String> = fs::read_dir(&folder)
            .into_iter()
            .flatten()
            .flatten()
            .filter(|e| e.path().is_dir())
            .filter_map(|e| e.file_name().into_string().ok())
            .filter(|n| check_name(n).is_ok_and(|checked| checked == n))
            .collect();
        names.sort_by_key(|n| n.to_lowercase());
        names.insert(0, String::new());
        names
    }

    fn take_in_dropped(&self, folder: &Path) {
        let zips = fs::read_dir(folder).into_iter().flatten().flatten();
        for path in zips
            .map(|e| e.path())
            .filter(|p| p.is_file() && p.extension().is_some_and(|e| e.eq_ignore_ascii_case("zip")))
        {
            match self.import_profile(&path) {
                Ok(_) => {
                    let _ = fs::remove_file(&path);
                }
                Err(e) => log::warn!("Vision: {} was not taken in: {e}", path.display()),
            }
        }
    }

    fn existing(&self, profile: &str) -> Result<PathBuf, Error> {
        let folder = self.profile_folder(profile);
        if profile.is_empty() || check_name(profile).is_ok() && folder.is_dir() {
            Ok(folder)
        } else {
            Err(Error::Missing(profile.into()))
        }
    }

    /// The checked name and folder of a profile that isn't there yet.
    fn free(&self, name: &str) -> Result<(String, PathBuf), Error> {
        let name = check_name(name)?;
        let folder = self.profile_folder(name);
        if folder.exists() {
            return Err(Error::Exists(name.into()));
        }
        Ok((name.into(), folder))
    }

    /// Saves the active profile and switches to another.
    pub fn open_profile(&mut self, profile: &str) -> Result<(), Error> {
        self.existing(profile)?;
        self.save();
        self.switch(profile)
    }

    fn switch(&mut self, profile: &str) -> Result<(), Error> {
        self.profiles.active = profile.into();
        self.load_all();
        Ok(self.profiles.write(&self.root)?)
    }

    /// Makes a profile with every setting at its default, and opens it.
    pub fn create_profile(&mut self, name: &str) -> Result<(), Error> {
        let (name, folder) = self.free(name)?;
        self.save();
        fs::create_dir_all(folder)?;
        self.switch(&name)
    }

    /// Copies a profile under a new name; the active one stays open.
    pub fn copy_profile(&mut self, profile: &str, name: &str) -> Result<(), Error> {
        let from = self.existing(profile)?;
        let (name, folder) = self.free(name)?;
        self.save();
        copy_folder(&from, &folder)?;
        if let Some(icon) = self.profiles.icons.get(profile).cloned() {
            self.profiles.icons.insert(name, icon);
        }
        Ok(self.profiles.write(&self.root)?)
    }

    pub fn rename_profile(&mut self, profile: &str, name: &str) -> Result<(), Error> {
        if profile.is_empty() {
            return Err(Error::Name("The default profile keeps its name"));
        }
        let from = self.existing(profile)?;
        let name = check_name(name)?.to_owned();
        if name == profile {
            return Ok(());
        }
        // A change of case is the same folder to Windows.
        if name.to_lowercase() != profile.to_lowercase() {
            self.free(&name)?;
        }
        self.save();
        fs::rename(from, self.profile_folder(&name))?;
        let list = &mut self.profiles;
        if list.active == profile {
            list.active.clone_from(&name);
        }
        for favourite in &mut list.favourites {
            if favourite == profile {
                favourite.clone_from(&name);
            }
        }
        if let Some(icon) = list.icons.remove(profile) {
            list.icons.insert(name, icon);
        }
        Ok(self.profiles.write(&self.root)?)
    }

    /// Deletes a profile's folder, opening the default one first when it was in use.
    pub fn delete_profile(&mut self, profile: &str) -> Result<(), Error> {
        if profile.is_empty() {
            return Err(Error::Name("The default profile can't be deleted"));
        }
        let folder = self.existing(profile)?;
        if self.profiles.active == profile {
            self.switch("")?;
        }
        fs::remove_dir_all(folder)?;
        self.profiles.favourites.retain(|f| f != profile);
        self.profiles.icons.remove(profile);
        Ok(self.profiles.write(&self.root)?)
    }

    pub fn is_favourite(&self, profile: &str) -> bool {
        self.profiles.favourites.iter().any(|f| f == profile)
    }

    pub fn set_favourite(&mut self, profile: &str, on: bool) -> Result<(), Error> {
        self.existing(profile)?;
        self.profiles.favourites.retain(|f| f != profile);
        if on {
            self.profiles.favourites.push(profile.into());
        }
        Ok(self.profiles.write(&self.root)?)
    }

    pub fn profile_icon(&self, profile: &str) -> &str {
        self.profiles.icons.get(profile).map_or(DEFAULT_ICON, |i| i)
    }

    pub fn set_profile_icon(&mut self, profile: &str, icon: &str) -> Result<(), Error> {
        self.existing(profile)?;
        if icon.is_empty() || icon == DEFAULT_ICON {
            self.profiles.icons.remove(profile);
        } else {
            self.profiles.icons.insert(profile.into(), icon.into());
        }
        Ok(self.profiles.write(&self.root)?)
    }

    pub fn controls_per_profile(&self) -> bool {
        self.profiles.controls
    }

    pub fn set_controls_per_profile(&mut self, on: bool) -> Result<(), Error> {
        self.profiles.controls = on;
        Ok(self.profiles.write(&self.root)?)
    }

    /// Writes a profile as a zip, without anything marked secret.
    pub fn export_profile(&mut self, profile: &str, to: &Path) -> Result<(), Error> {
        let folder = self.existing(profile)?;
        self.save();
        let part = to.with_extension("zip.part");
        let written = self.write_archive(&folder, &part);
        if written.is_ok() {
            fs::rename(&part, to)?;
        } else {
            let _ = fs::remove_file(&part);
        }
        written
    }

    fn write_archive(&self, folder: &Path, to: &Path) -> Result<(), Error> {
        let mut zip = zip::ZipWriter::new(fs::File::create(to)?);
        let mut files = Vec::new();
        if folder.is_dir() {
            list_files(folder, folder, &mut files)?;
        }
        for name in files {
            // Only settings; a file that could not be read or was being written stays here.
            if !name.ends_with(".json") {
                continue;
            }
            let bytes = fs::read(folder.join(&name))?;
            let Ok(mut map) = serde_json::from_slice::<Map<String, Json>>(&bytes) else {
                continue;
            };
            let is_it = |d: &&&'static dyn Document| name.strip_suffix(".json") == Some(d.id());
            for secret in self
                .documents
                .iter()
                .find(is_it)
                .map_or(vec![], |d| d.secrets())
            {
                map.remove(secret);
            }
            zip.start_file(name, zip::write::SimpleFileOptions::default())?;
            zip.write_all(&serde_json::to_vec_pretty(&map).map_err(io::Error::from)?)?;
        }
        zip.finish()?.sync_all()?;
        Ok(())
    }

    /// Unpacks an exported profile under the archive's name and returns it (with a number
    /// after it when that is taken). It isn't opened.
    pub fn import_profile(&self, archive: &Path) -> Result<String, Error> {
        let stem = archive
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or_default();
        let name = check_name(stem)?;
        let name = (1..)
            .map(|n| {
                if n == 1 {
                    name.to_owned()
                } else {
                    format!("{name} {n}")
                }
            })
            .find(|n| !self.profile_folder(n).exists())
            .expect("a free number is always found");
        let staging = self.root.join("profiles").join(format!(".import-{name}"));
        let _ = fs::remove_dir_all(&staging);
        let unpacked = unpack(archive, &staging).and_then(|()| {
            fs::rename(unwrap_folder(&staging), self.profile_folder(&name)).map_err(Error::Io)
        });
        let _ = fs::remove_dir_all(&staging);
        unpacked.map(|()| name)
    }
}

fn unpack(archive: &Path, into: &Path) -> Result<(), Error> {
    let mut zip = zip::ZipArchive::new(fs::File::open(archive)?)?;
    if zip.len() > MAX_FILES {
        return Err(Error::Archive("it holds too many files".into()));
    }
    fs::create_dir_all(into)?;
    let mut left = MAX_UNPACKED;
    let mut settings = false;
    for i in 0..zip.len() {
        let mut file = zip.by_index(i)?;
        let Some(name) = file.enclosed_name() else {
            return Err(Error::Archive(
                "a file in it points outside the profile".into(),
            ));
        };
        if file.is_dir() || name.starts_with("__MACOSX") {
            continue;
        }
        // Settings are all a profile holds, so nothing else is unpacked.
        if name.extension().is_none_or(|e| e != "json") {
            continue;
        }
        let mut bytes = Vec::new();
        file.by_ref().take(left + 1).read_to_end(&mut bytes)?;
        left = left
            .checked_sub(bytes.len() as u64)
            .ok_or_else(|| Error::Archive("it is too large".into()))?;
        let out = into.join(name);
        fs::create_dir_all(out.parent().unwrap_or(into))?;
        fs::write(out, bytes)?;
        settings = true;
    }
    if settings {
        Ok(())
    } else {
        Err(Error::Archive("there are no settings in it".into()))
    }
}

/// The one folder an archive of a folder holds, or the archive itself.
fn unwrap_folder(staging: &Path) -> PathBuf {
    let mut children = fs::read_dir(staging).into_iter().flatten().flatten();
    match (children.next(), children.next()) {
        (Some(only), None) if only.path().is_dir() => only.path(),
        _ => staging.into(),
    }
}

fn list_files(root: &Path, folder: &Path, out: &mut Vec<String>) -> io::Result<()> {
    for entry in fs::read_dir(folder)? {
        let entry = entry?;
        let kind = entry.file_type()?;
        if kind.is_dir() {
            list_files(root, &entry.path(), out)?;
        } else if kind.is_file()
            && let Some(name) = entry.path().strip_prefix(root).ok().and_then(Path::to_str)
        {
            out.push(name.replace('\\', "/"));
        }
    }
    out.sort();
    Ok(())
}

fn copy_folder(from: &Path, to: &Path) -> io::Result<()> {
    fs::create_dir_all(to)?;
    let mut files = Vec::new();
    if from.is_dir() {
        list_files(from, from, &mut files)?;
    }
    for name in files {
        let out = to.join(&name);
        fs::create_dir_all(out.parent().unwrap_or(to))?;
        fs::copy(from.join(&name), out)?;
    }
    Ok(())
}
