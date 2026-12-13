use crate::theme::tokens::{rgba_u8, ThemePalette};

/// Thème natif 3 : Darcula Crémeux (Ardoise torréfiée veloutée & parchemin chaud)
pub fn palette(glass_alpha: f32, window_alpha: f32) -> ThemePalette {
    let accent = rgba_u8(217, 155, 102, 1.0); // Miel ambré Darcula
    ThemePalette {
        is_dark: true,
        window_bg: rgba_u8(31, 29, 35, window_alpha),
        sidebar_bg: rgba_u8(39, 36, 44, (glass_alpha * 0.82).min(0.92)),
        surface: rgba_u8(45, 42, 51, glass_alpha),
        surface_elevated: rgba_u8(56, 52, 63, (glass_alpha + 0.14).min(0.96)),
        surface_subtle: rgba_u8(242, 233, 218, 0.06),
        surface_hover: rgba_u8(242, 233, 218, 0.105),
        surface_active: rgba_u8(242, 233, 218, 0.155),
        border: rgba_u8(242, 231, 212, 0.12),
        border_strong: rgba_u8(242, 231, 212, 0.22),
        specular: rgba_u8(250, 240, 224, 0.14),
        text_primary: rgba_u8(242, 233, 218, 1.0),
        text_secondary: rgba_u8(190, 180, 166, 1.0),
        text_muted: rgba_u8(140, 131, 120, 1.0),
        accent,
        accent_soft: accent.opacity(0.18),
        accent_contrast: rgba_u8(27, 23, 19, 1.0),
        heart: rgba_u8(230, 122, 115, 1.0),
        slider_track: rgba_u8(242, 233, 218, 0.22),
        shadow_color: rgba_u8(8, 7, 11, 0.48),
        ambient_primary: rgba_u8(217, 155, 102, 0.18),
        ambient_secondary: rgba_u8(154, 134, 184, 0.14),
        overlay_bg: rgba_u8(29, 27, 33, 0.95),
    }
}
