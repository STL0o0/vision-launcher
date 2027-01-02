//! The platform's look, given to the engine's extension point at startup (docs/layers.md): the colours,
//! sizes and fonts of the menus vanilla doesn't have (`docs/design-system.md`), and Vision's window
//! icon ([`crate::set_icon_png`]).
use horizon_client::menu_style::{
    Fonts, MenuStyle, Motion, OverlayColours, SettingsColours, Sizes, Surfaces,
};
use horizon_client::vision;
use horizon_theme as theme;

/// The switch for the menus' look: `vanilla` gives them none, so the settings pages, the HUD
/// kit's tab strip and the overlays draw in the engine's `NEUTRAL` look, the settings pages on
/// vanilla's own surfaces (`docs/ui-kit.md`, "Its look").
const STYLE_VAR: &str = "HORIZON_MENU_STYLE";

/// Minecraft's own icon, which the launcher fetched from Mojang for this player: it is in no
/// download of Vision's.
fn minecraft_icon() -> Option<&'static [u8]> {
    let file = std::fs::read(std::env::var_os("VISION_WINDOW_ICON")?).ok()?;
    horizon_client::window::decode_icon(&file)?;
    Some(file.leak())
}

/// Give the engine Horizon's menu look; call it once, before the first window opens.
pub(crate) fn give_menus() {
    if std::env::var(STYLE_VAR).is_ok_and(|v| v.eq_ignore_ascii_case("vanilla")) {
        return;
    }
    let blocks = theme::BLOCKS_DARK;
    vision::install_font();
    crate::set_icon_png(minecraft_icon().unwrap_or(include_bytes!("../../../packaging/icons/vision.png")));
    horizon_client::menu_style::install(MenuStyle {
        settings: SettingsColours {
            page: vision::PAGE,
            ink: vision::TEXT,
            ink_soft: 0xc5c9de,
            muted: vision::MUTED,
            outline: 0x0a0e12,
            accent: vision::ACCENT_HOVER,
            face: vision::ACCENT,
            face_hover: vision::ACCENT_HOVER,
            success: blocks.success,
            warn: blocks.warn,
            danger: blocks.danger,
        },
        overlay: OverlayColours {
            page: vision::PAGE,
            backdrop_muted: vision::MUTED,
            ink: vision::TEXT,
            ink_soft: 0xc5c9de,
            rule: vision::COMPONENT,
            accent: vision::ACCENT_HOVER,
            on_accent: 0xffffff,
            lit: vision::ACCENT,
            lit_edge: vision::ACCENT_HOVER,
        },
        sizes: Sizes {
            caption: theme::CAPTION.px,
            label: theme::LABEL.px,
            ui: theme::UI.px,
            body: theme::BODY.px,
            title: theme::TITLE.px,
            display: theme::DISPLAY.px,
            micro: theme::MICRO.px,
            radius: theme::RADIUS,
            radius_plate: theme::RADIUS_PLATE,
            control_large: theme::CONTROL_LARGE,
        },
        fonts: Some(Fonts {
            regular: vision::REGULAR,
            medium: vision::FONT,
            semibold: vision::SEMIBOLD,
            mono: vision::REGULAR,
        }),
        surfaces: Surfaces::Flat,
        motion: Motion {
            ms: theme::MOVE.ms,
            curve: theme::MOVE.curve,
        },
    });
}
