//! How a colour in the world mixes with what is behind it.
use horizon_client_render::gfx::vision_shapes::Blend;
use vision_config::choice;

choice! {
    pub enum Mix {
        Normal "normal" "Normal",
        Additive "additive" "Additive",
        Multiply "multiply" "Multiply",
        Screen "screen" "Screen",
        Invert "invert" "Invert",
        Subtract "subtract" "Subtract",
        Darken "darken" "Darken",
        Lighten "lighten" "Lighten",
    }
}

impl From<Mix> for Blend {
    fn from(mix: Mix) -> Self {
        Self::ALL[mix as usize]
    }
}
