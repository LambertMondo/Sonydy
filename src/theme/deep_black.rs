use crate::theme::tokens::{rgba_u8, ThemePalette};

/// Thème natif 2 : Noir Profond (Obsidienne OLED & verre fumé aux arêtes fines)
pub fn palette(glass_alpha: f32, window_alpha: f32) -> ThemePalette {
    let accent = rgba_u8(229, 192, 137, 1.0); // Champagne doré doux
    ThemePalette {
        is_dark: true,
        window_bg: rgba_u8(8, 8, 11, window_alpha),
        sidebar_bg: rgba_u8(16, 16, 21, (glass_alpha * 0.80).min(0.92)),
        surface: rgba_u8(19, 19, 25, glass_alpha),
        surface_elevated: rgba_u8(27, 27, 35, (glass_alpha + 0.14).min(0.96)),
        surface_subtle: rgba_u8(255, 255, 255, 0.05),
        surface_hover: rgba_u8(255, 255, 255, 0.09),
        surface_active: rgba_u8(255, 255, 255, 0.14),
        border: rgba_u8(255, 255, 255, 0.10),
        border_strong: rgba_u8(255, 255, 255, 0.19),
        specular: rgba_u8(255, 255, 255, 0.12),
        text_primary: rgba_u8(244, 242, 238, 1.0),
        text_secondary: rgba_u8(168, 164, 174, 1.0),
        text_muted: rgba_u8(120, 116, 127, 1.0),
        accent,
        accent_soft: accent.opacity(0.16),
        accent_contrast: rgba_u8(18, 16, 13, 1.0),
        heart: rgba_u8(239, 111, 108, 1.0),
        slider_track: rgba_u8(255, 255, 255, 0.20),
        shadow_color: rgba_u8(0, 0, 0, 0.56),
        ambient_primary: rgba_u8(229, 192, 137, 0.16),
        ambient_secondary: rgba_u8(114, 132, 186, 0.13),
        overlay_bg: rgba_u8(9, 9, 13, 0.96),
    }
}
