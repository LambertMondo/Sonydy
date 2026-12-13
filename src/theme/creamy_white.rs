use crate::theme::tokens::{rgba_u8, ThemePalette};

/// Thème natif 1 : Glassy Blanc Crème (Porcelaine chaude & verre givré lumineux)
pub fn palette(glass_alpha: f32, window_alpha: f32) -> ThemePalette {
    let accent = rgba_u8(184, 107, 67, 1.0); // Caramel chaud
    ThemePalette {
        is_dark: false,
        window_bg: rgba_u8(247, 242, 233, window_alpha),
        sidebar_bg: rgba_u8(255, 252, 246, (glass_alpha * 0.78).min(0.92)),
        surface: rgba_u8(255, 252, 246, glass_alpha),
        surface_elevated: rgba_u8(255, 253, 249, (glass_alpha + 0.14).min(0.97)),
        surface_subtle: rgba_u8(122, 104, 84, 0.068),
        surface_hover: rgba_u8(122, 104, 84, 0.115),
        surface_active: rgba_u8(122, 104, 84, 0.165),
        border: rgba_u8(120, 100, 78, 0.16),
        border_strong: rgba_u8(120, 100, 78, 0.26),
        specular: rgba_u8(255, 255, 255, 0.85),
        text_primary: rgba_u8(34, 29, 24, 1.0),
        text_secondary: rgba_u8(95, 85, 75, 1.0),
        text_muted: rgba_u8(127, 115, 104, 1.0),
        accent,
        accent_soft: accent.opacity(0.14),
        accent_contrast: rgba_u8(255, 250, 245, 1.0),
        heart: rgba_u8(201, 87, 74, 1.0),
        slider_track: rgba_u8(95, 85, 75, 0.25),
        shadow_color: rgba_u8(64, 48, 30, 0.12),
        ambient_primary: rgba_u8(212, 150, 106, 0.16),
        ambient_secondary: rgba_u8(154, 178, 162, 0.13),
        overlay_bg: rgba_u8(247, 242, 233, 0.95),
    }
}
