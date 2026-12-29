//! The pictures behind the pages and on the cards, all taken in Vision's own game
use std::sync::LazyLock;

use iced::widget::image::Handle;

macro_rules! scenes {
    ($($file:literal),* $(,)?) => {
        // Made once: every new handle would be another picture to decode
        static SCENES: LazyLock<Vec<Handle>> = LazyLock::new(|| {
            vec![$(Handle::from_bytes(
                include_bytes!(concat!("../assets/art/", $file, ".jpg")).as_slice(),
            )),*]
        });
    };
}

scenes!["game", "coast", "snow", "desert", "jungle", "night", "peaks"];

/// The picture of the game itself
pub fn game() -> Handle {
    SCENES[0].clone()
}

/// A world's picture: always the same one for the same folder
pub fn world(folder: &str) -> Handle {
    let sum = folder
        .bytes()
        .fold(7u32, |sum, byte| sum.wrapping_mul(31).wrapping_add(byte.into()));
    SCENES[1 + sum as usize % (SCENES.len() - 1)].clone()
}
