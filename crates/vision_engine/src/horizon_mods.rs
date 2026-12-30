//! Horizon mods Vision used to put into an instance's `horizon-mods/` folder. All of them are
//! part of the engine now, and the old files would do the same things a second time: two sprint
//! toggles hearing one key undo each other.
use std::{fs, io, path::Path};

const RETIRED: &[&str] = &["vision_menu", "vision_sprint"];

/// Takes the old mods out of `game_dir`. A failure never costs the launch
pub fn retire(game_dir: &Path) {
    for id in RETIRED {
        let path = game_dir.join("horizon-mods").join(format!("{id}.hmod"));
        match fs::remove_file(&path) {
            Err(err) if err.kind() != io::ErrorKind::NotFound => {
                tracing::warn!(%err, path = %path.display(), "couldn't remove an old Vision mod");
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_visions_old_mods_go() {
        let dir = std::env::temp_dir().join(format!("vision-hmods-{}", std::process::id()));
        let mods = dir.join("horizon-mods");
        fs::create_dir_all(&mods).unwrap();
        for name in ["vision_menu", "vision_sprint", "theirs"] {
            fs::write(mods.join(format!("{name}.hmod")), b"old").unwrap();
        }
        retire(&dir);
        let left: Vec<_> = fs::read_dir(&mods)
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect();
        assert_eq!(left, ["theirs.hmod"]);
        // Nothing there is fine too.
        fs::remove_dir_all(&dir).unwrap();
        retire(&dir);
    }
}
