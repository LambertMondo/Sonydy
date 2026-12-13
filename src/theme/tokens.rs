use crate::models::{AccentPreset, AppSettings, ThemeId};
use crate::theme::{creamy_darcula, creamy_white, deep_black};
use gpui::{Hsla, Rgba};

#[inline]
pub fn rgba_u8(r: u8, g: u8, b: u8, a: f32) -> Hsla {
    Rgba {
        r: r as f32 / 255.0,
        g: g as f32 / 255.0,
        b: b as f32 / 255.0,
        a: a.clamp(0.0, 1.0),
    }
    .into()
}

#[derive(Debug, Clone, Copy)]
pub struct ThemePalette {
    pub is_dark: bool,
    pub window_bg: Hsla,
    pub sidebar_bg: Hsla,
    pub surface: Hsla,
    pub surface_elevated: Hsla,
    pub surface_subtle: Hsla,
    pub surface_hover: Hsla,
    pub surface_active: Hsla,
    pub border: Hsla,
    pub border_strong: Hsla,
    pub specular: Hsla,
    pub text_primary: Hsla,
    pub text_secondary: Hsla,
    pub text_muted: Hsla,
    pub accent: Hsla,
    pub accent_soft: Hsla,
    pub accent_contrast: Hsla,
    pub heart: Hsla,
    pub slider_track: Hsla,
    pub shadow_color: Hsla,
    pub ambient_primary: Hsla,
    pub ambient_secondary: Hsla,
    pub overlay_bg: Hsla,
}

impl ThemePalette {
    pub fn resolve(settings: &AppSettings, track_ambient: Option<([u8; 3], [u8; 3])>) -> Self {
        let glass_alpha = (settings.glass_opacity.clamp(50, 96) as f32) / 100.0;
        let window_alpha = if settings.window_transparency {
            (glass_alpha + 0.10).min(0.94)
        } else {
            1.0
        };

        let mut palette = match settings.theme {
            ThemeId::CreamyWhite => creamy_white::palette(glass_alpha, window_alpha),
            ThemeId::DeepBlack => deep_black::palette(glass_alpha, window_alpha),
            ThemeId::CreamyDarcula => creamy_darcula::palette(glass_alpha, window_alpha),
        };

        // Apply custom accent preset if user overrode theme default
        if settings.accent != AccentPreset::ThemeDefault {
            let is_dark = settings.theme.is_dark();
            let (accent, contrast) = accent_colors(settings.accent, is_dark);
            palette.accent = accent;
            palette.accent_contrast = contrast;
            palette.accent_soft = accent.opacity(if is_dark { 0.18 } else { 0.14 });
        }

        // Apply ambient cover glow tint derived from current track's artwork
        if settings.ambient_glow {
            if let Some((c1, c2)) = track_ambient {
                let strength = if palette.is_dark { 0.22 } else { 0.16 };
                palette.ambient_primary = rgba_u8(c1[0], c1[1], c1[2], strength);
                palette.ambient_secondary = rgba_u8(c2[0], c2[1], c2[2], strength * 0.78);
            }
        } else {
            palette.ambient_primary = rgba_u8(0, 0, 0, 0.0);
            palette.ambient_secondary = rgba_u8(0, 0, 0, 0.0);
        }

        palette
    }

    pub fn preview_swatch(theme: ThemeId) -> (Hsla, Hsla, Hsla, Hsla) {
        match theme {
            ThemeId::CreamyWhite => (
                rgba_u8(247, 242, 233, 1.0),
                rgba_u8(255, 252, 246, 0.9),
                rgba_u8(184, 107, 67, 1.0),
                rgba_u8(34, 29, 24, 0.35),
            ),
            ThemeId::DeepBlack => (
                rgba_u8(8, 8, 11, 1.0),
                rgba_u8(24, 24, 31, 0.9),
                rgba_u8(229, 192, 137, 1.0),
                rgba_u8(244, 242, 238, 0.35),
            ),
            ThemeId::CreamyDarcula => (
                rgba_u8(31, 29, 35, 1.0),
                rgba_u8(52, 48, 58, 0.9),
                rgba_u8(217, 155, 102, 1.0),
                rgba_u8(242, 233, 218, 0.35),
            ),
        }
    }

    pub fn accent_swatch(preset: AccentPreset, is_dark: bool, theme_default: Hsla) -> Hsla {
        if preset == AccentPreset::ThemeDefault {
            return theme_default;
        }
        accent_colors(preset, is_dark).0
    }
}

fn accent_colors(preset: AccentPreset, is_dark: bool) -> (Hsla, Hsla) {
    match (preset, is_dark) {
        (AccentPreset::Caramel, false) => (rgba_u8(184, 107, 67, 1.0), rgba_u8(255, 250, 245, 1.0)),
        (AccentPreset::Caramel, true) => (rgba_u8(217, 147, 98, 1.0), rgba_u8(27, 20, 14, 1.0)),
        (AccentPreset::Champagne, false) => {
            (rgba_u8(156, 121, 62, 1.0), rgba_u8(255, 252, 245, 1.0))
        }
        (AccentPreset::Champagne, true) => (rgba_u8(229, 192, 137, 1.0), rgba_u8(22, 19, 13, 1.0)),
        (AccentPreset::Sauge, false) => (rgba_u8(76, 115, 95, 1.0), rgba_u8(247, 252, 249, 1.0)),
        (AccentPreset::Sauge, true) => (rgba_u8(130, 181, 153, 1.0), rgba_u8(15, 25, 20, 1.0)),
        (AccentPreset::Ardoise, false) => (rgba_u8(71, 104, 138, 1.0), rgba_u8(247, 251, 255, 1.0)),
        (AccentPreset::Ardoise, true) => (rgba_u8(135, 175, 212, 1.0), rgba_u8(14, 22, 31, 1.0)),
        (AccentPreset::Prune, false) => (rgba_u8(133, 78, 107, 1.0), rgba_u8(255, 248, 252, 1.0)),
        (AccentPreset::Prune, true) => (rgba_u8(199, 143, 176, 1.0), rgba_u8(26, 16, 23, 1.0)),
        (AccentPreset::ThemeDefault, _) => {
            (rgba_u8(184, 107, 67, 1.0), rgba_u8(255, 250, 245, 1.0))
        }
    }
}
