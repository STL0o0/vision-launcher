//! How a widget looks: its font, colours, background, size and when it is there. Every widget
//! has these options after its own.
use crate::{
    canvas::{Slant, Type},
    kind::{Kind, Row, Set},
    rows,
};
use horizon_client_render::vision::Weight;
use vision_config::{Category, Colour, Opt, choice, settings};

choice! {
    /// The widget's font.
    pub enum Font {
        Menu "menu" "Same as the menus",
        Vision "vision" "Vision",
        Minecraft "minecraft" "Minecraft",
    }
}
choice! {
    pub enum Heft { Regular "regular" "Regular", Medium "medium" "Medium", Bold "bold" "Bold" }
}
choice! {
    pub enum Case { Normal "normal" "Normal", Upper "upper" "UPPERCASE", Lower "lower" "lowercase" }
}
choice! {
    /// What the widget's key does.
    pub enum Press {
        Hold "hold" "While held",
        Toggle "toggle" "On each press",
        Both "both" "Tap to toggle, hold to peek",
    }
}
choice! {
    /// Where the text is in a widget of a fixed size, and which side its lines keep to.
    pub enum Side { Left "left" "Left", Middle "middle" "Middle", Right "right" "Right" }
}

settings! {
    /// The look every widget starts with. Changing it changes the widgets that still have it.
    pub struct Style in STYLE = ("hud_style", "HUD Style",
        "The look of every HUD at once. A HUD you have styled yourself keeps what you changed.",
        Category::Hud, icon = "paintbrush") {
        font: Font = Font::Menu => Opt::dropdown("Font", Font::CHOICES).at("General", "Text"),
        text_colour: Colour = Colour::new(0xFFFF_FFFF) => Opt::colour("Text colour").at("General", "Text"),
        text_scale: f32 = 1.0 => Opt::slider("Text size", 0.5, 4.0).step(0.1).unit("x").at("General", "Text"),
        weight: Heft = Heft::Regular => Opt::dropdown("Weight", Heft::CHOICES).at("General", "Text"),
        case: Case = Case::Normal => Opt::dropdown("Case", Case::CHOICES).at("General", "Text"),
        italic: bool = false => Opt::switch("Italic").at("General", "Text"),
        underline: bool = false => Opt::switch("Underline").at("General", "Text"),
        shadow: bool = false => Opt::switch("Shadow").at("General", "Shadow"),
        shadow_colour: Colour = Colour::new(0x4000_0000) => Opt::colour("Shadow colour").at("General", "Shadow").needs("shadow"),
        shadow_x: f32 = 2.0 => Opt::slider("Shadow right", -10.0, 10.0).step(0.5).unit(" px").at("General", "Shadow").needs("shadow"),
        shadow_y: f32 = 2.0 => Opt::slider("Shadow down", -10.0, 10.0).step(0.5).unit(" px").at("General", "Shadow").needs("shadow"),
        outlined: bool = false => Opt::switch("Shadow on every side").about("An outline round the letters in the shadow's colour.").at("General", "Shadow").needs("shadow"),
        background: bool = true => Opt::switch("Background").at("General", "Background"),
        back_colour: Colour = Colour::new(0x8000_0000) => Opt::colour("Background colour").at("General", "Background").needs("background"),
        radius: f32 = 4.0 => Opt::slider("Corner radius", 0.0, 20.0).step(1.0).unit(" px").at("General", "Background").needs("background"),
        border: bool = false => Opt::switch("Border").at("General", "Background"),
        border_colour: Colour = Colour::new(0xFF00_0000) => Opt::colour("Border colour").at("General", "Background").needs("border"),
        border_size: f32 = 1.0 => Opt::slider("Border width", 0.5, 8.0).step(0.5).unit(" px").at("General", "Background").needs("border"),
        pad_left: f32 = 4.0 => Opt::slider("Left", 0.0, 32.0).step(1.0).unit(" px").at("General", "Padding"),
        pad_right: f32 = 4.0 => Opt::slider("Right", 0.0, 32.0).step(1.0).unit(" px").at("General", "Padding"),
        pad_top: f32 = 4.0 => Opt::slider("Top", 0.0, 32.0).step(1.0).unit(" px").at("General", "Padding"),
        pad_bottom: f32 = 4.0 => Opt::slider("Bottom", 0.0, 32.0).step(1.0).unit(" px").at("General", "Padding"),
        scale: f32 = 1.0 => Opt::slider("Size", 0.5, 4.0).step(0.05).unit("x").at("General", "Size"),
        gui_scale: bool = true => Opt::switch("Follow the GUI scale").about("Off keeps the size the same whatever the game's GUI scale is.").at("General", "Size"),
    }
}

/// The options every widget has: the style's, and the ones of this widget only.
pub(crate) fn rows(kind: &Kind) -> Vec<Row> {
    use vision_config::Settings;
    let style = Style::default();
    let mut rows = Vec::new();
    if let Some((prefix, suffix)) = kind.affix {
        rows.extend(rows![
            "prefix": Opt::text("Text before").at("General", "Text around it") => prefix,
            "suffix": Opt::text("Text after").at("General", "Text around it") => suffix,
            "brackets": Opt::switch("Brackets").at("General", "Text around it") => kind.brackets,
        ]);
    }
    for option in Style::options() {
        let padding = option.group == "Padding";
        if padding && kind.sized.is_some() {
            continue;
        }
        let mut opt = option.clone();
        opt.category = "Look";
        let value = match option.key {
            "background" => vision_config::Value::Bool(kind.background),
            key => style.value(key).unwrap_or(vision_config::Value::None),
        };
        rows.push(Row { opt, value });
    }
    let (w, h) = kind.sized.unwrap_or((80.0, 20.0));
    if kind.sized.is_none() {
        rows.extend(rows![
            "fixed": Opt::switch("Fixed size").about("Stays this big whatever it says.").at("Look", "Size") => false,
        ]);
    }
    let sized = |opt: Opt| {
        if kind.sized.is_none() {
            opt.needs("fixed")
        } else {
            opt
        }
    };
    rows.extend(rows![
        "width": sized(Opt::slider("Width", 2.0, 400.0).step(1.0).unit(" px").at("Look", "Size")) => w,
        "height": sized(Opt::slider("Height", 2.0, 400.0).step(1.0).unit(" px").at("Look", "Size")) => h,
        "side": Opt::dropdown("Text keeps to the", Side::CHOICES).at("Look", "Text") => "left",
        "in_f3": Opt::switch("Show with the debug screen").at("When", "Shown") => true,
        "in_tab": Opt::switch("Show with the player list").at("When", "Shown") => true,
        "in_screens": Opt::switch("Show in menus").at("When", "Shown") => true,
        "in_chat": Opt::switch("Show in chat").at("When", "Shown") => true,
        "key": Opt::keys("Key").about("Shows this HUD when it is hidden and hides it when it is shown.").at("When", "Key") => vision_config::Keybind::none(),
        "press": Opt::dropdown("The key works", Press::CHOICES).at("When", "Key") => "hold",
    ]);
    rows
}

/// A widget's look, read from its options.
#[derive(Clone, Debug, PartialEq)]
pub struct Look {
    pub font: Font,
    pub weight: Heft,
    pub ink: u32,
    pub text_scale: f32,
    pub case: Case,
    pub italic: bool,
    pub underline: bool,
    /// The shadow's colour and offset, and whether it is all round.
    pub shadow: Option<(u32, (f32, f32), bool)>,
    pub back: Option<u32>,
    pub radius: f32,
    /// The border's colour and width.
    pub border: Option<(u32, f32)>,
    /// Left, top, right, bottom.
    pub pad: [f32; 4],
    pub scale: f32,
    pub gui_scale: bool,
    /// The size it is held at.
    pub fixed: Option<(f32, f32)>,
    pub side: f32,
    /// The point of itself it stays put by (0 to 1), which is where on the screen it is.
    pub pivot: (f32, f32),
    /// The widget draws its background itself, on each of its parts.
    pub tiled: bool,
    /// How wide the media player is in this widget's pixels, when it shows.
    pub player: Option<f32>,
}

impl Look {
    pub fn read(kind: &Kind, set: Set) -> Self {
        let pick = |key: &str, choices: vision_config::option::Choices| {
            let id = set.text(key);
            choices.iter().position(|c| c.0 == id).unwrap_or(0)
        };
        let pad = |key: &str| {
            if kind.sized.is_some() {
                0.0
            } else {
                set.num(key)
            }
        };
        let fixed = kind.sized.is_some() || set.on("fixed");
        let (least_w, least_h) = kind.least;
        Self {
            font: Font::ALL[pick("font", Font::CHOICES)],
            weight: Heft::ALL[pick("weight", Heft::CHOICES)],
            ink: set.ink("text_colour"),
            text_scale: set.num("text_scale").max(0.1),
            case: Case::ALL[pick("case", Case::CHOICES)],
            italic: set.on("italic"),
            underline: set.on("underline"),
            shadow: set.on("shadow").then(|| {
                let away = (set.num("shadow_x"), set.num("shadow_y"));
                (set.ink("shadow_colour"), away, set.on("outlined"))
            }),
            back: set.on("background").then(|| set.ink("back_colour")),
            radius: set.num("radius"),
            border: set
                .on("border")
                .then(|| (set.ink("border_colour"), set.num("border_size"))),
            pad: ["pad_left", "pad_top", "pad_right", "pad_bottom"].map(pad),
            scale: set.num("scale").max(0.1),
            gui_scale: set.on("gui_scale"),
            fixed: fixed.then(|| {
                (
                    set.num("width").max(least_w),
                    set.num("height").max(least_h),
                )
            }),
            side: pick("side", Side::CHOICES) as f32 / 2.0,
            tiled: kind.tiled,
            pivot: (0.0, 0.0),
            player: None,
        }
    }

    /// What the game does to its font's letters.
    pub fn slant(&self) -> Slant {
        Slant {
            // Vision's font has a cut of its own for it.
            bold: self.pixel() && self.weight == Heft::Bold,
            italic: self.italic,
        }
    }

    /// The space round the whole of what it shows.
    pub fn around(&self) -> [f32; 4] {
        if self.tiled { [0.0; 4] } else { self.pad }
    }

    /// Whether the widget's text is in the game's font.
    pub fn pixel(&self) -> bool {
        match self.font {
            Font::Menu => menu_is_pixel(),
            Font::Vision => false,
            Font::Minecraft => true,
        }
    }

    pub fn cased<'a>(&self, text: &'a str) -> std::borrow::Cow<'a, str> {
        match self.case {
            Case::Normal => text.into(),
            Case::Upper => text.to_uppercase().into(),
            Case::Lower => text.to_lowercase().into(),
        }
    }

    /// The font at the widget's own text size, `by` times that.
    pub fn cut_by(&self, by: f32) -> Type {
        let k = self.text_scale * by;
        if self.pixel() {
            return Type {
                size: 10.0 * k,
                weight: Weight::Pixel,
            };
        }
        let weight = match self.weight {
            Heft::Regular => 0,
            Heft::Medium => 1,
            Heft::Bold => 2,
        };
        let weight = match (self.font, weight) {
            // The menu's font is the chosen one.
            (Font::Menu, 0) => Weight::Regular,
            (Font::Menu, 1) => Weight::Medium,
            (Font::Menu, _) => Weight::SemiBold,
            _ => Weight::Own(weight),
        };
        Type {
            size: 8.0 * k,
            weight,
        }
    }
    pub fn cut(&self) -> Type {
        self.cut_by(1.0)
    }
    /// How high a line is, and how far one is from the next.
    pub fn line(&self) -> f32 {
        self.text_scale * if self.pixel() { 8.0 } else { 11.0 }
    }
    pub fn spacing(&self) -> f32 {
        self.text_scale * if self.pixel() { 10.0 } else { 12.0 }
    }
    /// The middle of a line's capitals from its top.
    pub fn middle(&self) -> f32 {
        self.text_scale * if self.pixel() { 3.5 } else { 5.5 }
    }
}

/// Whether the menus are in the game's font now; the game says so once a frame.
static MENU_PIXEL: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn menu_is_pixel() -> bool {
    MENU_PIXEL.load(std::sync::atomic::Ordering::Relaxed)
}

pub fn set_menu_font(minecraft: bool) {
    MENU_PIXEL.store(minecraft, std::sync::atomic::Ordering::Relaxed);
}
