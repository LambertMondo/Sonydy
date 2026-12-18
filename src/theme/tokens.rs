use crate::models::{AccentPreset, AppSettings, ThemeId};
use crate::theme::{creamy_darcula, creamy_white, deep_black};
use gpui::{linear_color_stop, linear_gradient, Background, Hsla, Rgba};

/// Canonical corner radius scale.
pub struct Radii;
impl Radii {
    /// Compact controls, chips, small cells.
    pub const CONTROL: f32 = 8.0;
    /// Content cards, albums, fields, choice groups.
    pub const CARD: f32 = 12.0;
    /// Major panels, player dock, CSD window.
    pub const PANEL: f32 = 16.0;
    /// Dialogs and sheets.
    pub const MODAL: f32 = 20.0;
    /// Pills, badges, round buttons.
    pub const PILL: f32 = 999.0;
}

/// Page color families (60-30-10 rule): tint only the active icon
/// and its soft pill (14–16 %), never the main Play button.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PageFamily {
    Home,
    MostPlayed,
    Albums,
    Favorites,
    Playlists,
}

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

#[inline]
pub fn mix_rgb(base: [u8; 3], tint: [u8; 3], factor: f32) -> [u8; 3] {
    let t = factor.clamp(0.0, 1.0);
    [
        (base[0] as f32 * (1.0 - t) + tint[0] as f32 * t).round() as u8,
        (base[1] as f32 * (1.0 - t) + tint[1] as f32 * t).round() as u8,
        (base[2] as f32 * (1.0 - t) + tint[2] as f32 * t).round() as u8,
    ]
}

/// WCAG 2.1 relative luminance of an sRGB `[r, g, b]` triplet.
pub fn relative_luminance_rgb(rgb: [u8; 3]) -> f64 {
    fn channel(c: u8) -> f64 {
        let s = c as f64 / 255.0;
        if s <= 0.03928 {
            s / 12.92
        } else {
            ((s + 0.055) / 1.055).powf(2.4)
        }
    }
    0.2126 * channel(rgb[0]) + 0.7152 * channel(rgb[1]) + 0.0722 * channel(rgb[2])
}

/// WCAG 2.1 contrast ratio between two opaque sRGB colors (1.0 to 21.0).
pub fn contrast_ratio_rgb(a: [u8; 3], b: [u8; 3]) -> f64 {
    let la = relative_luminance_rgb(a);
    let lb = relative_luminance_rgb(b);
    let (hi, lo) = if la >= lb { (la, lb) } else { (lb, la) };
    (hi + 0.05) / (lo + 0.05)
}

/// Tints cream paper `#FDFBF7` with 22 % of the cover's dominant color, then lightens it
/// toward white until `text_muted` and `accent` reach `min_contrast` (4.5:1 WCAG AA).
/// Content cards stay white `#FFFFFF`.
pub fn paper_tint_for(
    base_paper: [u8; 3],
    album_rgb: [u8; 3],
    text_muted_rgb: [u8; 3],
    accent_rgb: [u8; 3],
    min_contrast: f64,
) -> [u8; 3] {
    let share = 0.22f64;
    let mut r = base_paper[0] as f64 * (1.0 - share) + album_rgb[0] as f64 * share;
    let mut g = base_paper[1] as f64 * (1.0 - share) + album_rgb[1] as f64 * share;
    let mut b = base_paper[2] as f64 * (1.0 - share) + album_rgb[2] as f64 * share;

    for _ in 0..240 {
        let cand = [
            r.round().clamp(0.0, 255.0) as u8,
            g.round().clamp(0.0, 255.0) as u8,
            b.round().clamp(0.0, 255.0) as u8,
        ];
        if contrast_ratio_rgb(text_muted_rgb, cand) >= min_contrast
            && contrast_ratio_rgb(accent_rgb, cand) >= min_contrast
        {
            return cand;
        }
        r += (255.0 - r) * 0.03;
        g += (255.0 - g) * 0.03;
        b += (255.0 - b) * 0.03;
    }

    base_paper
}

#[derive(Debug, Clone, Copy)]
pub struct ThemePalette {
    pub is_dark: bool,
    /// Pure OLED black (`#000000`) prefers crisp borders over drop shadows.
    pub no_shadows: bool,
    /// Fully opaque root background (WCAG-tinted paper when light, `#000000` in OLED black).
    pub window_bg: Hsla,
    pub titlebar_bg: Hsla,
    pub sidebar_bg: Hsla,
    /// Content card surface (`#FFFFFF` when light, `#111111` in OLED black).
    pub surface: Hsla,
    /// Floating glass chrome (player dock, mobile bar, heart pill, toasts, dialogs).
    pub surface_elevated: Hsla,
    pub surface_subtle: Hsla,
    pub surface_hover: Hsla,
    pub surface_active: Hsla,
    /// Thin resting card border.
    pub border: Hsla,
    /// Stronger border for floating chrome.
    pub border_strong: Hsla,
    /// Hovered interactive card border (`accent` at 38 %).
    pub border_hover: Hsla,
    /// Tinted secondary button fill (`accent` at 8–10 %).
    pub tinted_bg: Hsla,
    /// Tinted secondary button border (`accent` at 38 %).
    pub tinted_border: Hsla,
    pub text_primary: Hsla,
    pub text_secondary: Hsla,
    pub text_muted: Hsla,
    /// Also the color of every active favorite heart, so it follows the chosen accent.
    pub accent: Hsla,
    pub accent_soft: Hsla,
    pub accent_contrast: Hsla,
    pub slider_track: Hsla,
    pub shadow_color: Hsla,
    /// Dominant color of the active cover (base of every ambient background).
    pub ambient_rgb: [u8; 3],
    /// User opacity `[0.55 ..= 0.96]` of floating surfaces.
    pub glass_alpha: f32,
    #[allow(dead_code)]
    pub ambient_primary: Hsla,
    #[allow(dead_code)]
    pub ambient_secondary: Hsla,
    #[allow(dead_code)]
    pub now_playing_veil: Hsla,

    // Reference sRGB values for automated WCAG tests
    pub window_bg_rgb: [u8; 3],
    #[allow(dead_code)]
    pub surface_rgb: [u8; 3],
    #[allow(dead_code)]
    pub text_primary_rgb: [u8; 3],
    #[allow(dead_code)]
    pub text_secondary_rgb: [u8; 3],
    pub text_muted_rgb: [u8; 3],
    pub accent_rgb: [u8; 3],
}

impl ThemePalette {
    pub fn resolve(settings: &AppSettings, track_ambient: Option<([u8; 3], [u8; 3])>) -> Self {
        let glass_alpha = (settings.glass_opacity.clamp(55, 96) as f32) / 100.0;

        let mut palette = match settings.theme {
            ThemeId::Graphite | ThemeId::Argent | ThemeId::Minuit => {
                super::osmose::palette(settings.theme, glass_alpha)
            }
            ThemeId::CreamyWhite => creamy_white::palette(glass_alpha),
            ThemeId::DeepBlack => deep_black::palette(glass_alpha),
            ThemeId::CreamyDarcula => creamy_darcula::palette(glass_alpha),
        };

        if settings.accent != AccentPreset::ThemeDefault {
            let is_dark = settings.theme.is_dark();
            let (accent_rgb, contrast_rgb) = accent_colors_rgb(settings.accent, is_dark);
            let accent = rgba_u8(accent_rgb[0], accent_rgb[1], accent_rgb[2], 1.0);
            palette.accent = accent;
            palette.accent_rgb = accent_rgb;
            palette.accent_contrast =
                rgba_u8(contrast_rgb[0], contrast_rgb[1], contrast_rgb[2], 1.0);
            palette.accent_soft = accent.opacity(if is_dark { 0.16 } else { 0.12 });
            palette.border_hover = accent.opacity(0.38);
            palette.tinted_bg = accent.opacity(if is_dark { 0.12 } else { 0.08 });
            palette.tinted_border = accent.opacity(0.38);
        }

        palette.glass_alpha = glass_alpha;
        if let Some((c1, _)) = track_ambient {
            palette.ambient_rgb = c1;
        }

        if settings.ambient_glow {
            if let Some((c1, c2)) = track_ambient {
                let strength = if palette.is_dark { 0.24 } else { 0.18 };
                palette.ambient_primary = rgba_u8(c1[0], c1[1], c1[2], strength);
                palette.ambient_secondary = rgba_u8(c2[0], c2[1], c2[2], strength * 0.78);

                // Top bar + rail: one fully opaque color, lightly tinted by the track
                // (no stacked layers, so no stray borders)
                let chrome_base = if ThemeId::OSMOSE.contains(&settings.theme) {
                    palette.window_bg_rgb
                } else if !palette.is_dark {
                    [248, 245, 239]
                } else if settings.theme == ThemeId::DeepBlack {
                    [10, 10, 10]
                } else {
                    [31, 29, 36]
                };
                let chrome_tinted =
                    mix_rgb(chrome_base, c1, if palette.is_dark { 0.08 } else { 0.10 });
                let chrome_col = rgba_u8(chrome_tinted[0], chrome_tinted[1], chrome_tinted[2], 1.0);
                palette.titlebar_bg = chrome_col;
                palette.sidebar_bg = chrome_col;

                // Cream White: WCAG AA (>= 4.5:1) tinted paper
                if settings.theme == ThemeId::CreamyWhite {
                    let tinted = paper_tint_for(
                        palette.window_bg_rgb,
                        c1,
                        palette.text_muted_rgb,
                        palette.accent_rgb,
                        4.5,
                    );
                    palette.window_bg_rgb = tinted;
                    palette.window_bg = rgba_u8(tinted[0], tinted[1], tinted[2], 1.0);
                }
            }
        } else {
            palette.ambient_primary = rgba_u8(0, 0, 0, 0.0);
            palette.ambient_secondary = rgba_u8(0, 0, 0, 0.0);
        }

        palette
    }

    /// Single-color ambient background for the open player:
    /// one GPU quad (soft gradient over the theme background),
    /// no overlap, no artifacts on rounded borders.
    pub fn now_playing_background(&self, beat: f32) -> Background {
        let base = self.window_bg_rgb;
        let (hi, lo) = if self.is_dark {
            (0.34, 0.08)
        } else {
            (0.32, 0.09)
        };
        let c_top = mix_rgb(base, self.ambient_rgb, hi + beat.clamp(0., 1.) * 0.18);
        let c_bot = mix_rgb(base, self.ambient_rgb, lo);
        linear_gradient(
            140.0,
            linear_color_stop(rgba_u8(c_top[0], c_top[1], c_top[2], 1.0), 0.0),
            linear_color_stop(rgba_u8(c_bot[0], c_bot[1], c_bot[2], 1.0), 1.0),
        )
    }

    /// Returns `(icon_and_text_color, soft_pill_bg)` for a page family,
    /// with WCAG AA (>= 4.5:1) contrast on `surface` and `sidebar_bg`.
    pub fn family_colors(&self, family: PageFamily) -> (Hsla, Hsla) {
        let fg = match (family, self.is_dark) {
            (PageFamily::Home, _) => self.accent,
            // Golden amber (Most played)
            (PageFamily::MostPlayed, false) => rgba_u8(154, 91, 6, 1.0), // #9A5B06 (>5.2:1 on white)
            (PageFamily::MostPlayed, true) => rgba_u8(246, 196, 83, 1.0), // #F6C453 (>11:1 on black)
            // Ocean / slate (Albums)
            (PageFamily::Albums, false) => rgba_u8(21, 94, 117, 1.0), // #155E75 (>7:1 on white)
            (PageFamily::Albums, true) => rgba_u8(103, 212, 232, 1.0), // #67D4E8 (>10:1 on black)
            // Rose / coral (Favorites)
            (PageFamily::Favorites, false) => rgba_u8(180, 52, 74, 1.0), // #B4344A (>5.9:1)
            (PageFamily::Favorites, true) => rgba_u8(244, 128, 146, 1.0), // #F48092 (>7.6:1)
            // Amethyst (Playlists)
            (PageFamily::Playlists, false) => rgba_u8(109, 64, 168, 1.0), // #6D40A8 (>6.8:1)
            (PageFamily::Playlists, true) => rgba_u8(188, 152, 240, 1.0), // #BC98F0 (>8.5:1)
        };
        let soft = fg.opacity(if self.is_dark { 0.16 } else { 0.12 });
        (fg, soft)
    }

    pub fn preview_swatch(theme: ThemeId) -> (Hsla, Hsla, Hsla, Hsla) {
        match theme {
            ThemeId::Graphite | ThemeId::Argent | ThemeId::Minuit => {
                let p = super::osmose::palette(theme, 0.76);
                (p.window_bg, p.surface, p.accent, p.text_secondary)
            }
            ThemeId::CreamyWhite => (
                rgba_u8(253, 251, 247, 1.0),
                rgba_u8(255, 255, 255, 1.0),
                rgba_u8(164, 88, 49, 1.0),
                rgba_u8(28, 25, 23, 0.35),
            ),
            ThemeId::DeepBlack => (
                rgba_u8(0, 0, 0, 1.0),
                rgba_u8(17, 17, 17, 1.0),
                rgba_u8(229, 192, 137, 1.0),
                rgba_u8(253, 251, 247, 0.35),
            ),
            ThemeId::CreamyDarcula => (
                rgba_u8(26, 24, 30, 1.0),
                rgba_u8(38, 35, 44, 1.0),
                rgba_u8(217, 155, 102, 1.0),
                rgba_u8(242, 233, 218, 0.35),
            ),
        }
    }

    pub fn accent_swatch(preset: AccentPreset, is_dark: bool, theme_default: Hsla) -> Hsla {
        if preset == AccentPreset::ThemeDefault {
            return theme_default;
        }
        let (rgb, _) = accent_colors_rgb(preset, is_dark);
        rgba_u8(rgb[0], rgb[1], rgb[2], 1.0)
    }
}

/// WCAG AA accents (>= 4.5:1 on light `#FDFBF7` and dark `#111111`).
fn accent_colors_rgb(preset: AccentPreset, is_dark: bool) -> ([u8; 3], [u8; 3]) {
    match (preset, is_dark) {
        (AccentPreset::Caramel, false) => ([164, 88, 49], [255, 251, 247]),
        (AccentPreset::Caramel, true) => ([222, 154, 106], [20, 14, 10]),
        (AccentPreset::Champagne, false) => ([136, 98, 34], [255, 252, 246]),
        (AccentPreset::Champagne, true) => ([232, 196, 140], [18, 15, 10]),
        (AccentPreset::Sauge, false) => ([10, 95, 90], [247, 253, 252]), // Clean teal #0A5F5A
        (AccentPreset::Sauge, true) => ([17, 181, 174], [7, 28, 27]),    // Dark teal #11B5AE
        (AccentPreset::Ardoise, false) => ([49, 86, 126], [248, 251, 255]),
        (AccentPreset::Ardoise, true) => ([135, 180, 224], [12, 19, 28]),
        (AccentPreset::Prune, false) => ([124, 62, 98], [255, 248, 252]),
        (AccentPreset::Prune, true) => ([206, 146, 184], [24, 14, 21]),
        (AccentPreset::ThemeDefault, false) => ([164, 88, 49], [255, 251, 247]),
        (AccentPreset::ThemeDefault, true) => ([229, 192, 137], [18, 15, 10]),
    }
}
