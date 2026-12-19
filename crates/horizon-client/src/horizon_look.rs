//! Horizon's look, given to the engine's extension points at startup (docs/layers.md): the
//! windows' icon and the colours, sizes and fonts of the menus vanilla doesn't have
//! (`docs/design-system.md`).
//! Its own module so it can leave the engine crate as a pure file move, for the official
//! executable to call.
use horizon_client::menu_style::{
    Fonts, MenuStyle, OverlayColours, SettingsColours, Sizes, Surfaces,
};
use horizon_theme as theme;

/// The switch for the menus' look: `vanilla` gives them none, so the settings pages, the HUD
/// kit's tab strip and the overlays draw in the engine's `NEUTRAL` look, the settings pages on
/// vanilla's own surfaces (`docs/ui-kit.md`, "Its look").
const STYLE_VAR: &str = "HORIZON_MENU_STYLE";

/// "Always and Forever"'s colours, from the Windows launcher's frame (`love_chrome.rs`).
const LOVE_PANEL: u32 = 0x140b20;
const LOVE_LAVENDER: u32 = 0xc4b5fd;
const LOVE_PILL_EDGE: u32 = 0xa78bfa;
const LOVE_CARD: u32 = 0x5b2d9e;

/// Give the engine Horizon's look; call it once, before the first window opens.
pub(crate) fn give() {
    horizon_client::window::set_icon_png(theme::ICON_PNG);
    if std::env::var(STYLE_VAR).is_ok_and(|v| v.eq_ignore_ascii_case("vanilla")) {
        return;
    }
    let (blocks, dark) = (theme::BLOCKS_DARK, theme::DARK);
    horizon_client::menu_style::install(MenuStyle {
        settings: SettingsColours {
            // "Always and Forever": the Windows launcher's purple-black panel and purples.
            page: LOVE_PANEL,
            ink: blocks.ink,
            ink_soft: blocks.ink_soft,
            muted: blocks.muted,
            outline: blocks.outline,
            accent: LOVE_PILL_EDGE,
            face: LOVE_CARD,
            // The face's hover, lighter than `face`: the settings screen's own shade.
            face_hover: 0x6a36b4,
            success: blocks.success,
            warn: blocks.warn,
            danger: blocks.danger,
        },
        overlay: OverlayColours {
            page: LOVE_PANEL,
            backdrop_muted: theme::BACKDROP_MUTED,
            ink: dark.ink,
            ink_soft: dark.ink_soft,
            rule: dark.rule,
            accent: LOVE_PILL_EDGE,
            on_accent: 0xffffff,
            lit: LOVE_PILL_EDGE,
            lit_edge: LOVE_LAVENDER,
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
            regular: theme::fonts::GEIST_REGULAR,
            medium: theme::fonts::GEIST_MEDIUM,
            semibold: theme::fonts::GEIST_SEMIBOLD,
            mono: theme::fonts::GEIST_MONO,
        }),
        surfaces: Surfaces::Flat,
    });
}
