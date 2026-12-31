//! The pictures behind the pages and on the cards, all taken in Vision's own game
use std::sync::{LazyLock, OnceLock};

use iced::widget::image::Handle;

/// How big a photo on the front page is made, in pixels
const PHOTO: (u32, u32) = (360, 310);

macro_rules! scenes {
    ($($file:literal),* $(,)?) => {
        // Made once: every new handle would be another picture to decode
        static SCENES: LazyLock<Vec<Handle>> = LazyLock::new(|| {
            FILES.iter().map(|file| Handle::from_bytes(*file)).collect()
        });
        static FILES: &[&[u8]] = &[$(include_bytes!(concat!("../assets/art/", $file, ".jpg"))),*];
    };
}

scenes!["camp", "coast", "snow", "desert", "jungle", "night", "peaks"];

/// The picture of the game itself
pub fn game() -> Handle {
    SCENES[0].clone()
}

/// A world's picture: always the same one for the same folder
pub fn world(folder: &str) -> Handle {
    SCENES[place(folder)].clone()
}

/// The same picture small, cut to the shape of a photo; no folder is the game itself
pub fn photo(folder: Option<&str>) -> Handle {
    static PHOTOS: LazyLock<Vec<OnceLock<Handle>>> =
        LazyLock::new(|| FILES.iter().map(|_| OnceLock::new()).collect());
    let at = folder.map_or(0, place);
    let make = || {
        let Ok(picture) = ::image::load_from_memory(FILES[at]) else {
            return SCENES[at].clone();
        };
        let (wide, high) = PHOTO;
        let small = picture.resize_to_fill(wide, high, ::image::imageops::FilterType::Triangle);
        Handle::from_rgba(wide, high, small.into_rgba8().into_raw())
    };
    PHOTOS[at].get_or_init(make).clone()
}

fn place(folder: &str) -> usize {
    let sum = folder
        .bytes()
        .fold(7u32, |sum, byte| sum.wrapping_mul(31).wrapping_add(byte.into()));
    1 + sum as usize % (FILES.len() - 1)
}
