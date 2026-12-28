//! Vision's built-in mods whose originals are under the GNU Affero General Public License: they
//! are, too. See `LICENSES/AGPL-3.0.txt` and `THIRD_PARTY_NOTICES.md`.
#![forbid(unsafe_code)]
pub mod sprint;

use vision_config::{Module, keybind::Press};
use vision_hud::Kind;

/// Every mod with settings here.
pub fn modules() -> Vec<&'static dyn Module> {
    vec![&sprint::SPRINT]
}

/// The HUDs they bring.
pub static HUDS: &[&Kind] = &[&sprint::STATE];

/// A key or button went down while the player plays.
pub fn pressed(press: &Press) {
    sprint::pressed(press);
}
