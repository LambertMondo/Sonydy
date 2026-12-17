use crate::theme::tokens::{rgba_u8, ThemePalette};

/// Thème natif 3 : Darcula Crémeux (Ardoise torréfiée veloutée & parchemin chaud,
/// surfaces nettes et contours fins, verre uniquement sur la chrome flottante).
pub fn palette(glass_alpha: f32) -> ThemePalette {
    let accent_rgb = [220, 158, 106]; // Miel ambré Darcula (>7.5:1 sur #26232C)
    let accent = rgba_u8(accent_rgb[0], accent_rgb[1], accent_rgb[2], 1.0);
    let window_bg_rgb = [26, 24, 30]; // #1A181E ardoise profonde
    let surface_rgb = [38, 35, 44]; // #26232C carte solide
    let text_primary_rgb = [245, 237, 224]; // Parchemin chaud
    let text_secondary_rgb = [198, 188, 174];
    let text_muted_rgb = [154, 145, 134]; // >5.1:1 sur #26232C

    ThemePalette {
        is_dark: true,
        no_shadows: false,
        window_bg: rgba_u8(window_bg_rgb[0], window_bg_rgb[1], window_bg_rgb[2], 1.0),
        titlebar_bg: rgba_u8(31, 29, 36, 1.0),
        sidebar_bg: rgba_u8(31, 29, 36, 1.0),
        surface: rgba_u8(surface_rgb[0], surface_rgb[1], surface_rgb[2], 1.0),
        surface_elevated: rgba_u8(48, 44, 56, (glass_alpha + 0.14).clamp(0.86, 0.96)),
        surface_subtle: rgba_u8(46, 43, 53, 1.0),
        surface_hover: rgba_u8(245, 237, 224, 0.075),
        surface_active: rgba_u8(245, 237, 224, 0.13),
        border: rgba_u8(245, 237, 224, 0.068),
        border_strong: rgba_u8(245, 237, 224, 0.20),
        border_hover: accent.opacity(0.38),
        tinted_bg: accent.opacity(0.12),
        tinted_border: accent.opacity(0.38),
        text_primary: rgba_u8(text_primary_rgb[0], text_primary_rgb[1], text_primary_rgb[2], 1.0),
        text_secondary: rgba_u8(text_secondary_rgb[0], text_secondary_rgb[1], text_secondary_rgb[2], 1.0),
        text_muted: rgba_u8(text_muted_rgb[0], text_muted_rgb[1], text_muted_rgb[2], 1.0),
        accent,
        accent_soft: accent.opacity(0.16),
        accent_contrast: rgba_u8(24, 19, 15, 1.0),
        heart: rgba_u8(236, 122, 118, 1.0),
        slider_track: rgba_u8(245, 237, 224, 0.22),
        shadow_color: rgba_u8(8, 7, 11, 0.36),
        ambient_rgb: [220, 158, 106],
        glass_alpha,
        ambient_primary: rgba_u8(220, 158, 106, 0.22),
        ambient_secondary: rgba_u8(154, 134, 184, 0.16),
        now_playing_veil: rgba_u8(20, 17, 24, 0.54),
        window_bg_rgb,
        surface_rgb,
        text_primary_rgb,
        text_secondary_rgb,
        text_muted_rgb,
        accent_rgb,
    }
}
