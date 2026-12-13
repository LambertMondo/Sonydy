use crate::theme::tokens::{rgba_u8, ThemePalette};

/// Thème natif 1 : Glassy Blanc Crème (Porcelaine chaude & verre givré lumineux — 100% opaque)
pub fn palette(glass_alpha: f32) -> ThemePalette {
    let accent = rgba_u8(184, 107, 67, 1.0); // Caramel chaud
    ThemePalette {
        is_dark: false,
        window_bg: rgba_u8(246, 240, 230, 1.0),
        titlebar_bg: rgba_u8(251, 247, 240, 0.86),
        sidebar_bg: rgba_u8(255, 252, 246, (glass_alpha * 0.88).clamp(0.68, 0.94)),
        surface: rgba_u8(255, 252, 246, glass_alpha.clamp(0.62, 0.95)),
        surface_elevated: rgba_u8(255, 253, 249, (glass_alpha + 0.14).clamp(0.84, 0.98)),
        surface_subtle: rgba_u8(122, 104, 84, 0.075),
        surface_hover: rgba_u8(122, 104, 84, 0.125),
        surface_active: rgba_u8(122, 104, 84, 0.18),
        border: rgba_u8(120, 100, 78, 0.17),
        border_strong: rgba_u8(120, 100, 78, 0.28),
        specular: rgba_u8(255, 255, 255, 0.90),
        text_primary: rgba_u8(34, 29, 24, 1.0),
        text_secondary: rgba_u8(92, 82, 72, 1.0),
        text_muted: rgba_u8(124, 112, 101, 1.0),
        accent,
        accent_soft: accent.opacity(0.15),
        accent_contrast: rgba_u8(255, 250, 245, 1.0),
        heart: rgba_u8(201, 87, 74, 1.0),
        slider_track: rgba_u8(95, 85, 75, 0.26),
        shadow_color: rgba_u8(64, 48, 30, 0.14),
        ambient_primary: rgba_u8(212, 150, 106, 0.22),
        ambient_secondary: rgba_u8(154, 178, 162, 0.18),
        main_blur_veil: rgba_u8(246, 240, 230, 0.80),
        now_playing_veil: rgba_u8(246, 240, 230, 0.64),
    }
}
