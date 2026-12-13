use crate::theme::tokens::{rgba_u8, ThemePalette};

/// Thème natif 3 : Darcula Crémeux (Ardoise torréfiée veloutée & parchemin chaud — 100% opaque)
pub fn palette(glass_alpha: f32) -> ThemePalette {
    let accent = rgba_u8(217, 155, 102, 1.0); // Miel ambré Darcula
    ThemePalette {
        is_dark: true,
        window_bg: rgba_u8(31, 29, 35, 1.0),
        titlebar_bg: rgba_u8(36, 33, 41, 0.88),
        sidebar_bg: rgba_u8(39, 36, 45, (glass_alpha * 0.88).clamp(0.70, 0.94)),
        surface: rgba_u8(46, 43, 53, glass_alpha.clamp(0.62, 0.94)),
        surface_elevated: rgba_u8(57, 53, 65, (glass_alpha + 0.14).clamp(0.84, 0.97)),
        surface_subtle: rgba_u8(242, 233, 218, 0.065),
        surface_hover: rgba_u8(242, 233, 218, 0.115),
        surface_active: rgba_u8(242, 233, 218, 0.165),
        border: rgba_u8(242, 231, 212, 0.13),
        border_strong: rgba_u8(242, 231, 212, 0.23),
        specular: rgba_u8(250, 240, 224, 0.15),
        text_primary: rgba_u8(242, 233, 218, 1.0),
        text_secondary: rgba_u8(194, 184, 170, 1.0),
        text_muted: rgba_u8(144, 135, 124, 1.0),
        accent,
        accent_soft: accent.opacity(0.20),
        accent_contrast: rgba_u8(27, 23, 19, 1.0),
        heart: rgba_u8(230, 122, 115, 1.0),
        slider_track: rgba_u8(242, 233, 218, 0.24),
        shadow_color: rgba_u8(8, 7, 11, 0.50),
        ambient_primary: rgba_u8(217, 155, 102, 0.24),
        ambient_secondary: rgba_u8(154, 134, 184, 0.18),
        main_blur_veil: rgba_u8(31, 29, 35, 0.78),
        now_playing_veil: rgba_u8(31, 29, 35, 0.58),
    }
}
