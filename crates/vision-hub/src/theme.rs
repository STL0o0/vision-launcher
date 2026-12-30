//! The menu's colours and shapes. The palettes are OneConfig's; Catppuccin and Nord are the
//! works of their own projects (MIT).
use vision_config::choice;

/// Colours as ARGB, radii in design pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Theme {
    pub page: u32,
    pub sidebar: u32,
    pub chip: u32,
    pub card: u32,
    /// Fields and buttons.
    pub control: u32,
    pub popup: u32,
    pub border: u32,
    pub text: u32,
    pub muted: u32,
    /// Text on the accent.
    pub on_accent: u32,
    pub accent: u32,
    pub thumb: u32,
    pub star: u32,
    /// The rail of a switch or slider that is off.
    pub track: u32,
    pub danger: u32,
    pub warning: u32,
    pub success: u32,
    pub info: u32,
    pub light: bool,
    /// What the corners of each kind of thing are rounded by, times this.
    pub round: f32,
    /// Like Minecraft: square corners, icons of pixels, and picking it picks the game's font.
    pub pixel: bool,
}

/// Corner radii: small controls, buttons and entries, cards, the window and popups.
pub const XS: f32 = 6.0;
pub const SM: f32 = 8.0;
pub const MD: f32 = 16.0;
pub const LG: f32 = 20.0;

choice! {
    /// The palettes a player can pick.
    pub enum Palette {
        Dark "dark" "Vision Dark",
        Light "light" "Vision Light",
        MinecraftDark "minecraft_dark" "Minecraft Dark",
        MinecraftLight "minecraft_light" "Minecraft Light",
        GlassDark "glass_dark" "Glass Dark",
        GlassLight "glass_light" "Glass Light",
        Latte "latte" "Catppuccin Latte",
        Frappe "frappe" "Catppuccin Frappé",
        Macchiato "macchiato" "Catppuccin Macchiato",
        Mocha "mocha" "Catppuccin Mocha",
        Nord "nord" "Nord",
        NordLight "nord_light" "Nord Light",
        Custom "custom" "My theme",
    }
}

/// The palettes whose corners the player can round.
pub const ROUND: &[&str] = &[
    "dark",
    "light",
    "glass_dark",
    "glass_light",
    "latte",
    "frappe",
    "macchiato",
    "mocha",
    "nord",
    "nord_light",
    "custom",
];

/// Vision's blue.
pub const ACCENT: u32 = 0xFF40_5DFF;

const BASE: Theme = Theme {
    page: 0xC411_171C,
    sidebar: 0xB315_1C22,
    chip: 0xB223_2D32,
    card: 0x5923_2D32,
    control: 0xFF1A_2229,
    popup: 0xFF1A_2229,
    border: 0x1AFF_FFFF,
    text: 0xFFD5_DBFF,
    muted: 0xFF8A_90A6,
    on_accent: 0xFFFF_FFFF,
    accent: ACCENT,
    thumb: 0xFFFF_FFFF,
    star: 0xFFFF_D700,
    track: 0xFF4A_5264,
    danger: 0xFFFB_7971,
    warning: 0xFFDC_9100,
    success: 0xFF19_B66F,
    info: 0xFF00_AAEC,
    light: false,
    round: 1.0,
    pixel: false,
};

impl Theme {
    /// Vision's own dark, for which the lobby and the pause menu were drawn.
    fn is_own(&self) -> bool {
        !self.light && self.text == BASE.text && self.popup == BASE.popup
    }
    /// Words over the lobby and the pause menu, and what glows there.
    pub fn bright(&self) -> u32 {
        if self.is_own() { 0xFFFF_FFFF } else { self.text }
    }
    /// Quieter words there.
    pub fn soft(&self) -> u32 {
        if self.is_own() {
            0xFFC6_CCDA
        } else {
            vision_hud::canvas::blend(self.muted | 0xFF00_0000, self.text, 0.6)
        }
    }
    /// What the world behind those menus fades into, so that the words can be read.
    pub fn night(&self) -> u32 {
        let page = self.page | 0xFF00_0000;
        match (self.is_own(), self.light) {
            (true, _) => 0xFF0B_0F13,
            (_, true) => page,
            _ => vision_hud::canvas::blend(page, 0xFF00_0000, 0.3),
        }
    }
    /// The glass of their cards, and its edge.
    pub fn glass(&self) -> (u32, u32) {
        if self.is_own() {
            return (0xA80E_1318, 0x1FFF_FFFF);
        }
        let seen = if self.light { 0.8 } else { 0.7 };
        (fade(self.page | 0xFF00_0000, seen), self.border)
    }
}

impl Palette {
    pub fn theme(self) -> Theme {
        let light = Theme {
            danger: 0xFF97_1A1E,
            warning: 0xFF6C_4500,
            success: 0xFF00_5932,
            info: 0xFF00_5375,
            light: true,
            ..BASE
        };
        // page, sidebar, chip, card, control, popup, border
        let on = |t: Theme, c: [u32; 7], ink: [u32; 7]| Theme {
            page: c[0],
            sidebar: c[1],
            chip: c[2],
            card: c[3],
            control: c[4],
            popup: c[5],
            border: c[6],
            text: ink[0],
            muted: ink[1],
            on_accent: ink[2],
            thumb: ink[3],
            star: ink[4],
            track: ink[5],
            accent: ink[6],
            ..t
        };
        match self {
            Palette::Dark | Palette::Custom => BASE,
            Palette::MinecraftDark => Theme {
                border: 0x26FF_FFFF,
                round: 0.0,
                pixel: true,
                ..BASE
            },
            Palette::MinecraftLight => Theme {
                border: 0x8093_98B0,
                round: 0.0,
                pixel: true,
                ..Palette::Light.theme()
            },
            Palette::Light => on(
                light,
                [
                    0xE0D0_D7F3,
                    0xE0C8_CFEB,
                    0xB0EB_F2FF,
                    0xB0EB_F2FF,
                    0xFFE8_EBF9,
                    0xFFEE_F0FB,
                    0x4DA3_A3A3,
                ],
                [
                    0xFF1B_2236,
                    0xFF4E_5661,
                    0xFFFF_FFFF,
                    0xFF1A_2229,
                    0xFFB5_7D00,
                    0xFFA9_B0CC,
                    ACCENT,
                ],
            ),
            Palette::GlassDark => on(
                BASE,
                [
                    0x8C16_181D,
                    0x9912_1419,
                    0x7322_252C,
                    0x6620_232A,
                    0x7322_252C,
                    0xE616_181D,
                    0x24FF_FFFF,
                ],
                [
                    0xFFFF_FFFF,
                    0xB3FF_FFFF,
                    0xFFFF_FFFF,
                    0xFFFF_FFFF,
                    0xFFFF_D60A,
                    0x59FF_FFFF,
                    0xFF0A_84FF,
                ],
            ),
            Palette::GlassLight => on(
                light,
                [
                    0xA6FA_FBFF,
                    0xB8F2_F4F9,
                    0x66FF_FFFF,
                    0x57FF_FFFF,
                    0x66FF_FFFF,
                    0xF2F6_F8FC,
                    0x8CFF_FFFF,
                ],
                [
                    0xFF0E_1118,
                    0x9E0E_1118,
                    0xFFFF_FFFF,
                    0xFFFF_FFFF,
                    0xFFC9_8A00,
                    0x590E_1118,
                    0xFF00_7AFF,
                ],
            ),
            Palette::Latte => on(
                light,
                [
                    0xE0EF_F1F5,
                    0xE0E6_E9EF,
                    0x80CC_D0DA,
                    0x80DC_E0E8,
                    0xFFDC_E0E8,
                    0xFFE6_E9EF,
                    0x99BC_C0CC,
                ],
                [
                    0xFF4C_4F69,
                    0xFF6C_6F85,
                    0xFFEF_F1F5,
                    0xFF4C_4F69,
                    0xFFDF_8E1D,
                    0xFFAC_B0BE,
                    0xFF88_39EF,
                ],
            ),
            Palette::Frappe => on(
                BASE,
                [
                    0xC430_3446,
                    0xB329_2C3C,
                    0xB241_4559,
                    0x5941_4559,
                    0xFF41_4559,
                    0xFF29_2C3C,
                    0x8051_576D,
                ],
                [
                    0xFFC6_D0F5,
                    0xFF83_8BA7,
                    0xFF23_2634,
                    0xFFC6_D0F5,
                    0xFFE5_C890,
                    0xFF62_6880,
                    0xFFCA_9EE6,
                ],
            ),
            Palette::Macchiato => on(
                BASE,
                [
                    0xC424_273A,
                    0xB31E_2030,
                    0xB236_3A4F,
                    0x5936_3A4F,
                    0xFF36_3A4F,
                    0xFF1E_2030,
                    0x8049_4D64,
                ],
                [
                    0xFFCA_D3F5,
                    0xFF80_87A2,
                    0xFF18_1926,
                    0xFFCA_D3F5,
                    0xFFEE_D49F,
                    0xFF5B_6078,
                    0xFFC6_A0F6,
                ],
            ),
            Palette::Mocha => on(
                BASE,
                [
                    0xC41E_1E2E,
                    0xB318_1825,
                    0xB231_3244,
                    0x5931_3244,
                    0xFF31_3244,
                    0xFF18_1825,
                    0x8045_475A,
                ],
                [
                    0xFFCD_D6F4,
                    0xFF7F_849C,
                    0xFF11_111B,
                    0xFFCD_D6F4,
                    0xFFF9_E2AF,
                    0xFF58_5B70,
                    0xFFCB_A6F7,
                ],
            ),
            Palette::Nord => on(
                BASE,
                [
                    0xC42E_3440,
                    0xB33B_4252,
                    0xB243_4C5E,
                    0x5943_4C5E,
                    0xFF43_4C5E,
                    0xFF3B_4252,
                    0x804C_566A,
                ],
                [
                    0xFFEC_EFF4,
                    0x99D8_DEE9,
                    0xFF2E_3440,
                    0xFFEC_EFF4,
                    0xFFEB_CB8B,
                    0xFF4C_566A,
                    0xFF88_C0D0,
                ],
            ),
            Palette::NordLight => on(
                light,
                [
                    0xE0EC_EFF4,
                    0xE0E5_E9F0,
                    0x80D8_DEE9,
                    0x80E5_E9F0,
                    0xFFD8_DEE9,
                    0xFFE5_E9F0,
                    0x99D8_DEE9,
                ],
                [
                    0xFF2E_3440,
                    0xFF4C_566A,
                    0xFFEC_EFF4,
                    0xFF2E_3440,
                    0xFFD0_8770,
                    0x664C_566A,
                    0xFF5E_81AC,
                ],
            ),
        }
    }
}

/// Black or white, whichever reads better on `argb`.
pub fn ink_on(argb: u32) -> u32 {
    let part = |shift: u32| ((argb >> shift & 255) as f32 / 255.0).powf(2.2);
    let light = 0.2126 * part(16) + 0.7152 * part(8) + 0.0722 * part(0);
    if light > 0.4 {
        0xFF11_1318
    } else {
        0xFFFF_FFFF
    }
}

pub use vision_hud::canvas::fade;
