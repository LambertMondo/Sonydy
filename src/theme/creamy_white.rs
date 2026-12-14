use crate::theme::tokens::{rgba_u8, ThemePalette};

/// Thème natif 1 : Glassy Blanc Crème (« The Clean Aperture » — papier `#FDFBF7`,
/// cartes blanches `#FFFFFF` nettes, chrome flottante en verre dépoli lumineux).
pub fn palette(glass_alpha: f32) -> ThemePalette {
    let accent_rgb = [164, 88, 49]; // Caramel profond (5.4:1 WCAG AA sur #FDFBF7)
    let accent = rgba_u8(accent_rgb[0], accent_rgb[1], accent_rgb[2], 1.0);
    let window_bg_rgb = [253, 251, 247]; // #FDFBF7 papier chaud
    let surface_rgb = [255, 255, 255]; // #FFFFFF cartes nettes
    let text_primary_rgb = [28, 25, 23]; // #1C1917 encre chaude
    let text_secondary_rgb = [78, 72, 66]; // >8:1
    let text_muted_rgb = [108, 101, 94]; // >5.2:1 sur #FDFBF7

    ThemePalette {
        is_dark: false,
        no_shadows: false,
        window_bg: rgba_u8(window_bg_rgb[0], window_bg_rgb[1], window_bg_rgb[2], 1.0),
        // Barre haute & rail latéral unifiés : même porcelaine par défaut légèrement translucide
        // laissant affleurer le flou velouté de la pochette active de façon homogène.
        titlebar_bg: rgba_u8(248, 245, 239, 1.0),
        sidebar_bg: rgba_u8(248, 245, 239, 1.0),
        surface: rgba_u8(surface_rgb[0], surface_rgb[1], surface_rgb[2], 1.0), // Cartes blanches propres
        surface_elevated: rgba_u8(255, 254, 251, (glass_alpha + 0.14).clamp(0.86, 0.97)), // Chrome flottante
        surface_subtle: rgba_u8(244, 241, 235, 1.0),
        surface_hover: rgba_u8(120, 106, 90, 0.08),
        surface_active: rgba_u8(120, 106, 90, 0.14),
        border: rgba_u8(226, 221, 212, 0.95),
        border_strong: rgba_u8(204, 196, 184, 0.95),
        border_hover: accent.opacity(0.38),
        tinted_bg: accent.opacity(0.08),
        tinted_border: accent.opacity(0.38),
        text_primary: rgba_u8(text_primary_rgb[0], text_primary_rgb[1], text_primary_rgb[2], 1.0),
        text_secondary: rgba_u8(text_secondary_rgb[0], text_secondary_rgb[1], text_secondary_rgb[2], 1.0),
        text_muted: rgba_u8(text_muted_rgb[0], text_muted_rgb[1], text_muted_rgb[2], 1.0),
        accent,
        accent_soft: accent.opacity(0.12),
        accent_contrast: rgba_u8(255, 251, 247, 1.0),
        heart: rgba_u8(184, 54, 68, 1.0),
        slider_track: rgba_u8(120, 108, 96, 0.22),
        shadow_color: rgba_u8(48, 36, 24, 0.10),
        ambient_rgb: [212, 150, 106],
        glass_alpha,
        ambient_primary: rgba_u8(212, 150, 106, 0.18),
        ambient_secondary: rgba_u8(154, 178, 162, 0.14),
        now_playing_veil: rgba_u8(253, 251, 247, 0.56),
        window_bg_rgb,
        surface_rgb,
        text_primary_rgb,
        text_secondary_rgb,
        text_muted_rgb,
        accent_rgb,
    }
}
