//! Player heads with a hat of voxels (Vision's 3D Skins): the models the game made for the skins
//! that heads were drawn with, and the skins it has yet to look at.
use crate::block_entity_render::ModelPart;
use std::{
    cell::Cell,
    collections::{HashMap, HashSet},
    sync::{
        Arc, Mutex, PoisonError, RwLock,
        atomic::{AtomicU8, Ordering},
    },
};

/// Where a head is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    /// A block, or worn.
    World = 1,
    Item = 2,
}

#[derive(Default)]
struct Heads {
    made: HashMap<String, Arc<ModelPart>>,
    wanted: Mutex<HashSet<String>>,
}

static HEADS: RwLock<Option<Heads>> = RwLock::new(None);
/// The places with 3D hats, as bits.
static ON: AtomicU8 = AtomicU8::new(0);

/// Forgets the models, for another size. Heads get 3D hats in `places`.
pub fn reset(places: &[Place]) {
    let bits = places.iter().fold(0, |bits, &place| bits | place as u8);
    *HEADS.write().unwrap_or_else(PoisonError::into_inner) = (bits != 0).then(Heads::default);
    ON.store(bits, Ordering::Relaxed);
}

/// The model for a player head with the atlas image `skin`, when it has one of its own.
pub fn head(skin: &str, place: Place) -> Option<Arc<ModelPart>> {
    if ON.load(Ordering::Relaxed) & place as u8 == 0 {
        return None;
    }
    let heads = HEADS.read().unwrap_or_else(PoisonError::into_inner);
    let heads = heads.as_ref()?;
    let made = heads.made.get(skin).cloned();
    if made.is_none() {
        let mut wanted = heads.wanted.lock().unwrap_or_else(PoisonError::into_inner);
        if !wanted.contains(skin) {
            wanted.insert(skin.to_owned());
        }
    }
    made
}

thread_local! {
    static WORN: Cell<bool> = const { Cell::new(false) };
}

/// Draws the item of a head that somebody wears.
pub fn worn(draw: impl FnOnce()) {
    let before = WORN.replace(true);
    draw();
    WORN.set(before);
}

/// [`head`] for one drawn as an item.
pub fn item_head(skin: &str) -> Option<Arc<ModelPart>> {
    let place = if WORN.get() {
        Place::World
    } else {
        Place::Item
    };
    head(skin, place)
}

/// Makes the models that heads asked for, as far as `make` can. Whether there are new ones.
pub fn make(make: impl Fn(&str) -> Option<ModelPart>) -> bool {
    if ON.load(Ordering::Relaxed) == 0 {
        return false;
    }
    let new: Vec<_> = {
        let heads = HEADS.read().unwrap_or_else(PoisonError::into_inner);
        let Some(heads) = heads.as_ref() else {
            return false;
        };
        let wanted = heads.wanted.lock().unwrap_or_else(PoisonError::into_inner);
        let made = |skin: &String| Some((skin.clone(), Arc::new(make(skin)?)));
        wanted.iter().filter_map(made).collect()
    };
    if new.is_empty() {
        return false;
    }
    let mut heads = HEADS.write().unwrap_or_else(PoisonError::into_inner);
    if let Some(heads) = heads.as_mut() {
        let wanted = heads
            .wanted
            .get_mut()
            .unwrap_or_else(PoisonError::into_inner);
        for (skin, model) in new {
            wanted.remove(&skin);
            heads.made.insert(skin, model);
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_head_gets_its_model_once_it_was_asked_for() {
        let model = |_: &str| {
            Some(ModelPart {
                pose: [0.0; 9],
                polygons: Vec::new(),
                children: Vec::new(),
            })
        };
        assert!(head("a", Place::World).is_none());
        assert!(!make(model));
        reset(&[Place::World]);
        assert!(head("a", Place::Item).is_none());
        assert!(!make(model));
        assert!(head("a", Place::World).is_none());
        assert!(!make(|_| None));
        assert!(make(model));
        assert!(!make(model));
        assert!(head("a", Place::World).is_some());
        reset(&[]);
        assert!(head("a", Place::World).is_none());
    }
}
