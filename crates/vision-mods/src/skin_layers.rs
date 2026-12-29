//! The outer layer of a skin as pixels that stand off the body: hats, jackets, sleeves and
//! trousers, on players and on player heads. A port of LegacySkinLayers (Polyfrost, GPL-3.0),
//! based on tr7zw's 3D Skin Layers.
use vision_config::{Category, Opt, settings};

settings! {
    pub struct SkinLayers in SKIN_LAYERS = ("skin_layers", "3D Skins",
        "Gives the hat, jacket, sleeves and trousers of a skin a thickness of their own.",
        Category::Render, "enabled", icon = "cube") {
        enabled: bool = false => Opt::switch("Enabled").at("General", "Layers"),
        hat: bool = true => Opt::switch("Hat").at("General", "Layers").needs("enabled"),
        jacket: bool = true => Opt::switch("Jacket").at("General", "Layers").needs("enabled"),
        left_sleeve: bool = true => Opt::switch("Left sleeve").at("General", "Layers").needs("enabled"),
        right_sleeve: bool = true => Opt::switch("Right sleeve").at("General", "Layers").needs("enabled"),
        left_pants: bool = true => Opt::switch("Left trouser leg").at("General", "Layers").needs("enabled"),
        right_pants: bool = true => Opt::switch("Right trouser leg").at("General", "Layers").needs("enabled"),
        distance: f32 = 14.0 => Opt::slider("Distance", 5.0, 40.0).step(1.0).unit(" blocks")
            .about("Players further away have flat layers.").at("General", "Layers").needs("enabled"),
        limbs: f32 = 1.15 => Opt::slider("Arms, legs and body", 1.001, 1.4).step(0.001)
            .about("How far these layers stand off the body.").at("General", "Sizes").needs("enabled"),
        body: f32 = 1.05 => Opt::slider("Jacket width", 1.001, 1.4).step(0.001).at("General", "Sizes").needs("enabled"),
        head: f32 = 1.18 => Opt::slider("Hat", 1.001, 1.25).step(0.001).at("General", "Sizes").needs("enabled"),
        hand: f32 = 1.1 => Opt::slider("Own sleeve", 1.02, 1.3).step(0.001)
            .about("The sleeve on your arm in first person.").at("General", "Sizes").needs("enabled"),
        skulls: bool = true => Opt::switch("Player heads")
            .about("Heads that are placed or worn have a 3D hat too.").at("General", "Heads").needs("enabled"),
        skull_items: bool = true => Opt::switch("Head items")
            .about("So do heads in an inventory, in a hand or on the ground.").at("General", "Heads").needs("enabled").needs("skulls"),
        skull: f32 = 1.1 => Opt::slider("Size", 1.001, 1.2).step(0.001).at("General", "Heads").needs("enabled").needs("skulls"),
    }
}

/// Whose layer it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wearer {
    Player,
    /// The player's own arm in first person.
    Hand,
    /// A player's head by itself.
    Skull,
}

/// How much bigger than the body's part the layer `part` is, along x, y and z. `None` along an
/// axis leaves it as long as it is; `None` for all leaves the layer flat.
pub fn size(set: &SkinLayers, part: &str, wearer: Wearer) -> Option<[Option<f32>; 3]> {
    let limb = match wearer {
        Wearer::Hand => set.hand,
        _ => set.limbs,
    };
    let (on, size) = match part {
        "hat" => {
            let size = if wearer == Wearer::Skull {
                set.skull
            } else {
                set.head
            };
            (set.hat || wearer == Wearer::Skull, [Some(size); 3])
        }
        "jacket" => (set.jacket, [Some(set.body), None, Some(set.limbs)]),
        "left_sleeve" => (set.left_sleeve, [Some(limb), None, Some(limb)]),
        "right_sleeve" => (set.right_sleeve, [Some(limb), None, Some(limb)]),
        "left_pants" => (set.left_pants, [Some(limb), None, Some(limb)]),
        "right_pants" => (set.right_pants, [Some(limb), None, Some(limb)]),
        _ => return None,
    };
    (set.enabled && on).then_some(size)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_layer_has_its_own_switch_and_size() {
        let mut set = SkinLayers {
            enabled: true,
            jacket: false,
            hat: false,
            ..Default::default()
        };
        let sleeve = |wearer| size(&set, "left_sleeve", wearer);
        assert_eq!(sleeve(Wearer::Player), Some([Some(1.15), None, Some(1.15)]));
        assert_eq!(sleeve(Wearer::Hand), Some([Some(1.1), None, Some(1.1)]));
        assert_eq!(size(&set, "jacket", Wearer::Player), None);
        assert_eq!(size(&set, "hat", Wearer::Player), None);
        // A head by itself is all hat.
        assert_eq!(size(&set, "hat", Wearer::Skull), Some([Some(1.1); 3]));
        assert_eq!(size(&set, "body", Wearer::Player), None);
        set.enabled = false;
        assert_eq!(size(&set, "left_sleeve", Wearer::Player), None);
    }
}
