use crate::theme::tokens::{rgba_u8, ThemePalette};

/// Thème natif 2 : Noir Profond OLED (« The Clean Aperture » — noir pur `#000000`,
/// gris strictement neutres R = G = B, séparation par contours fins sans ombres portées).
pub fn palette(glass_alpha: f32) -> ThemePalette {
    let accent_rgb = [229, 192, 137]; // Champagne doré doux (>12:1 sur #111111)
    let accent = rgba_u8(accent_rgb[0], accent_rgb[1], accent_rgb[2], 1.0);
    let window_bg_rgb = [0, 0, 0]; // #000000 OLED natif
    let surface_rgb = [17, 17, 17]; // #111111 gris neutre pur
    let text_primary_rgb = [253, 251, 247]; // #FDFBF7
    let text_secondary_rgb = [212, 212, 212]; // #D4D4D4 gris neutre
    let text_muted_rgb = [148, 148, 148]; // #949494 (>6:1 sur #111111)

    ThemePalette {
        is_dark: true,
        no_shadows: true,
        window_bg: rgba_u8(0, 0, 0, 1.0),
        titlebar_bg: rgba_u8(10, 10, 10, 1.0),
        sidebar_bg: rgba_u8(10, 10, 10, 1.0),
        surface: rgba_u8(17, 17, 17, 1.0),    // #111111 carte solide neutre
        surface_elevated: rgba_u8(24, 24, 24, (glass_alpha + 0.14).clamp(0.86, 0.96)), // Verre fumé neutre
        surface_subtle: rgba_u8(26, 26, 26, 1.0), // #1A1A1A contrôle neutre
        surface_hover: rgba_u8(255, 255, 255, 0.07),
        surface_active: rgba_u8(255, 255, 255, 0.12),
        border: rgba_u8(42, 42, 42, 1.0),        // #2A2A2A contour net OLED
        border_strong: rgba_u8(56, 56, 56, 1.0), // #383838 contour chrome
        border_hover: accent.opacity(0.38),
        tinted_bg: accent.opacity(0.12),
        tinted_border: accent.opacity(0.38),
        text_primary: rgba_u8(text_primary_rgb[0], text_primary_rgb[1], text_primary_rgb[2], 1.0),
        text_secondary: rgba_u8(text_secondary_rgb[0], text_secondary_rgb[1], text_secondary_rgb[2], 1.0),
        text_muted: rgba_u8(text_muted_rgb[0], text_muted_rgb[1], text_muted_rgb[2], 1.0),
        accent,
        accent_soft: accent.opacity(0.16),
        accent_contrast: rgba_u8(16, 14, 11, 1.0),
        heart: rgba_u8(244, 120, 126, 1.0),
        slider_track: rgba_u8(255, 255, 255, 0.20),
        shadow_color: rgba_u8(0, 0, 0, 0.0), // Zéro ombre sur le noir OLED
        ambient_rgb: [229, 192, 137],
        glass_alpha,
        ambient_primary: rgba_u8(229, 192, 137, 0.20),
        ambient_secondary: rgba_u8(120, 120, 120, 0.14),
        now_playing_veil: rgba_u8(8, 8, 10, 0.54),
        window_bg_rgb,
        surface_rgb,
        text_primary_rgb,
        text_secondary_rgb,
        text_muted_rgb,
        accent_rgb,
    }
}
