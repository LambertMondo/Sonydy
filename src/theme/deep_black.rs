use crate::theme::tokens::{rgba_u8, ThemePalette};

/// Thème natif 2 : Noir Profond (Obsidienne OLED & verre fumé aux arêtes fines — 100% opaque)
pub fn palette(glass_alpha: f32) -> ThemePalette {
    let accent = rgba_u8(229, 192, 137, 1.0); // Champagne doré doux
    ThemePalette {
        is_dark: true,
        window_bg: rgba_u8(9, 9, 13, 1.0),
        titlebar_bg: rgba_u8(14, 14, 19, 0.86),
        sidebar_bg: rgba_u8(16, 16, 22, (glass_alpha * 0.88).clamp(0.68, 0.94)),
        surface: rgba_u8(20, 20, 27, glass_alpha.clamp(0.60, 0.94)),
        surface_elevated: rgba_u8(28, 28, 36, (glass_alpha + 0.14).clamp(0.84, 0.97)),
        surface_subtle: rgba_u8(255, 255, 255, 0.055),
        surface_hover: rgba_u8(255, 255, 255, 0.10),
        surface_active: rgba_u8(255, 255, 255, 0.15),
        border: rgba_u8(255, 255, 255, 0.11),
        border_strong: rgba_u8(255, 255, 255, 0.21),
        specular: rgba_u8(255, 255, 255, 0.14),
        text_primary: rgba_u8(244, 242, 238, 1.0),
        text_secondary: rgba_u8(174, 170, 180, 1.0),
        text_muted: rgba_u8(126, 122, 134, 1.0),
        accent,
        accent_soft: accent.opacity(0.18),
        accent_contrast: rgba_u8(18, 16, 13, 1.0),
        heart: rgba_u8(239, 111, 108, 1.0),
        slider_track: rgba_u8(255, 255, 255, 0.22),
        shadow_color: rgba_u8(0, 0, 0, 0.58),
        ambient_primary: rgba_u8(229, 192, 137, 0.22),
        ambient_secondary: rgba_u8(114, 132, 186, 0.18),
        main_blur_veil: rgba_u8(9, 9, 13, 0.78),
        now_playing_veil: rgba_u8(9, 9, 13, 0.58),
    }
}
