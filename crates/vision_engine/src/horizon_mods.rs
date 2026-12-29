//! The Horizon mods Vision carries: Rust/WebAssembly rewrites of OneClient's
//! extras (their source is in the first Vision repository). Before a Horizon launch they are
//! copied into the instance's `horizon-mods/` folder. Each one is switched on in
//! `horizon-mods.txt` the first time only, so a player who turns one off in Options > Mods
//! keeps it off.
use std::{fs, io, path::Path};

/// The folder of `.hmod` files beside `options.txt`
const DIR: &str = "horizon-mods";
/// Which mods are on, beside `options.txt`, as `mod.<id>:true` lines
const LIST: &str = "horizon-mods.txt";

struct Bundled {
    id: &'static str,
    bytes: &'static [u8],
}

const BUNDLED: &[Bundled] = &[Bundled {
    id: "vision_sprint",
    bytes: include_bytes!("../horizon-mods/vision_sprint.hmod"),
}];

/// Mods Vision used to install and no longer does: its menus are part of the engine now
const RETIRED: &[&str] = &["vision_menu"];

/// Puts Vision's mods into `game_dir`. A failure costs only the mods, never the launch
pub fn install(game_dir: &Path) {
    if let Err(err) = install_into(game_dir, BUNDLED) {
        tracing::warn!(%err, dir = %game_dir.display(), "couldn't install Vision's Horizon mods");
    }
}

fn install_into(game_dir: &Path, mods: &[Bundled]) -> io::Result<()> {
    let dir = game_dir.join(DIR);
    fs::create_dir_all(&dir)?;
    for id in RETIRED {
        match fs::remove_file(dir.join(format!("{id}.hmod"))) {
            Err(err) if err.kind() != io::ErrorKind::NotFound => return Err(err),
            _ => {}
        }
    }
    for bundled in mods {
        let path = dir.join(format!("{}.hmod", bundled.id));
        let current = fs::read(&path).ok();
        if current.as_deref() != Some(bundled.bytes) {
            fs::write(&path, bundled.bytes)?;
        }
    }
    let list_path = game_dir.join(LIST);
    let list = fs::read_to_string(&list_path).unwrap_or_default();
    let ids: Vec<&str> = mods.iter().map(|m| m.id).collect();
    if let Some(updated) = with_first_time_on(&list, &ids) {
        fs::write(&list_path, updated)?;
    }
    Ok(())
}

/// The list with a `mod.<id>:true` line for each id it has no line for yet, or `None` when
/// every id already has one (on or off: that's the player's choice)
fn with_first_time_on(list: &str, ids: &[&str]) -> Option<String> {
    let missing: Vec<&str> = ids
        .iter()
        .copied()
        .filter(|id| {
            let key = format!("mod.{id}:");
            !list.lines().any(|line| line.trim_start().starts_with(&key))
        })
        .collect();
    if missing.is_empty() {
        return None;
    }
    let mut out = list.to_owned();
    if !out.is_empty() && !out.ends_with('\n') {
        out.push('\n');
    }
    for id in missing {
        out.push_str(&format!("mod.{id}:true\n"));
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_mods_are_switched_on_once() {
        assert_eq!(
            with_first_time_on("", &["vision_sprint"]).as_deref(),
            Some("mod.vision_sprint:true\n")
        );
        assert_eq!(
            with_first_time_on("mod.other:true", &["vision_sprint"]).as_deref(),
            Some("mod.other:true\nmod.vision_sprint:true\n")
        );
    }

    #[test]
    fn a_mod_the_player_turned_off_stays_off() {
        assert_eq!(
            with_first_time_on("mod.vision_sprint:false\n", &["vision_sprint"]),
            None
        );
    }

    #[test]
    fn installs_files_and_list() {
        let dir = std::env::temp_dir().join(format!("vision-hmods-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let mods = [Bundled {
            id: "demo",
            bytes: b"hmod",
        }];
        install_into(&dir, &mods).unwrap();
        fs::write(dir.join("horizon-mods/vision_menu.hmod"), b"old").unwrap();
        install_into(&dir, &mods).unwrap();
        assert!(!dir.join("horizon-mods/vision_menu.hmod").exists());
        assert_eq!(
            fs::read(dir.join("horizon-mods/demo.hmod")).unwrap(),
            b"hmod"
        );
        assert_eq!(
            fs::read_to_string(dir.join(LIST)).unwrap(),
            "mod.demo:true\n"
        );
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn the_bundled_mods_are_real_packages() {
        for bundled in BUNDLED {
            // A .hmod is a zip
            assert!(
                bundled.bytes.starts_with(b"PK"),
                "{} isn't a package",
                bundled.id
            );
        }
    }
}
