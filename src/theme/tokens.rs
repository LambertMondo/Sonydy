use crate::models::{AccentPreset, AppSettings, ThemeId};
use crate::theme::{creamy_darcula, creamy_white, deep_black};
use gpui::{linear_color_stop, linear_gradient, Background, Hsla, Rgba};

/// Échelle canonique de rayons (« The Clean Aperture » — CamerInd AppRadii).
pub struct Radii;
impl Radii {
    /// Contrôles compacts, puces, petites cellules.
    pub const CONTROL: f32 = 8.0;
    /// Cartes de contenu, albums, champs, ChoiceGroup.
    pub const CARD: f32 = 12.0;
    /// Panneaux majeurs, dock lecteur, fenêtre CSD.
    pub const PANEL: f32 = 16.0;
    /// Modales et feuilles.
    pub const MODAL: f32 = 20.0;
    /// Pilules, badges, boutons ronds.
    pub const PILL: f32 = 999.0;
}

/// Familles chromatiques d'orientation (règle 60-30-10 inspirée de `PageFamily` CamerInd) :
/// colore uniquement le picto actif et sa pastille douce (14–16 %), jamais le bouton Play principal.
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

/// Luminance relative WCAG 2.1 d'un triplet sRGB `[r, g, b]`.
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

/// Rapport de contraste WCAG 2.1 entre deux couleurs opaques sRGB (de 1.0 à 21.0).
pub fn contrast_ratio_rgb(a: [u8; 3], b: [u8; 3]) -> f64 {
    let la = relative_luminance_rgb(a);
    let lb = relative_luminance_rgb(b);
    let (hi, lo) = if la >= lb { (la, lb) } else { (lb, la) };
    (hi + 0.05) / (lo + 0.05)
}

/// Port exact de `AppColors.paperTintFor` (CamerInd) :
/// teinte le papier crème `#FDFBF7` de 22 % de la couleur dominante de la pochette active,
/// puis l'éclaircit automatiquement vers le blanc jusqu'à garantir `min_contrast` (4.5:1 WCAG AA)
/// pour `text_muted` ET `accent`. Les cartes de contenu restent blanches `#FFFFFF`.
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
    /// En thème Noir OLED pur (`#000000`), on privilégie des contours nets sans ombres portées.
    pub no_shadows: bool,
    /// Fond racine 100 % opaque (papier `#FDFBF7` teinté WCAG en clair, `#000000` en Noir OLED).
    pub window_bg: Hsla,
    pub titlebar_bg: Hsla,
    pub sidebar_bg: Hsla,
    /// Surface de carte de contenu (aplat propre : `#FFFFFF` en clair, `#111111` en Noir OLED).
    pub surface: Hsla,
    /// Chrome flottante en verre (dock lecteur, barre mobile capsule, pastille cœur, toasts, modales).
    pub surface_elevated: Hsla,
    pub surface_subtle: Hsla,
    pub surface_hover: Hsla,
    pub surface_active: Hsla,
    /// Contour fin de carte au repos (`AppBorders.card()`).
    pub border: Hsla,
    /// Contour renforcé / chrome flottante.
    pub border_strong: Hsla,
    /// Contour d'une carte interactive au survol (`accent` à 38 %).
    pub border_hover: Hsla,
    /// Remplissage teinté d'un bouton secondaire (`accent` à 8–10 %).
    pub tinted_bg: Hsla,
    /// Contour d'un bouton secondaire teinté (`accent` à 38 %).
    pub tinted_border: Hsla,
    pub text_primary: Hsla,
    pub text_secondary: Hsla,
    pub text_muted: Hsla,
    pub accent: Hsla,
    pub accent_soft: Hsla,
    pub accent_contrast: Hsla,
    pub heart: Hsla,
    pub slider_track: Hsla,
    pub shadow_color: Hsla,
    /// Couleur unique dominante issue de la pochette active (base de tous les fonds atmosphériques).
    pub ambient_rgb: [u8; 3],
    /// Opacité utilisateur `[0.55 ..= 0.96]` des surfaces flottantes.
    pub glass_alpha: f32,
    #[allow(dead_code)]
    pub ambient_primary: Hsla,
    #[allow(dead_code)]
    pub ambient_secondary: Hsla,
    #[allow(dead_code)]
    pub now_playing_veil: Hsla,

    // Valeurs sRGB de référence pour tests WCAG automatisés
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

                // Cadre barre haute + rail : une seule couleur unifiée 100 % opaque légèrement
                // nuancée par la teinte unique du morceau (zéro calques empilés = zéro bordure parasite)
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

                // En thème clair Blanc Crème : papier teinté WCAG AA >= 4.5:1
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

    /// Fond atmosphérique mono-couleur à variation d'opacité pour le lecteur agrandi :
    /// un seul quad GPU (dégradé doux d'une seule couleur sur le fond du thème) ->
    /// zéro superposition, zéro parasite sur les bordures arrondies.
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

    /// Fond mono-couleur à opacité variable pour le lecteur flottant (dock bureau, mini-lecteur
    /// mobile et carte lecteur grand écran) — peint directement sur le conteneur (1 seul quad).
    pub fn floating_player_background(&self, ambient_enabled: bool) -> Background {
        if !ambient_enabled {
            return self.surface_elevated.into();
        }
        let base = self.surface_rgb;
        let alpha = (self.glass_alpha + 0.115).clamp(0.84, 0.96);
        let (hi, lo) = if self.is_dark {
            (0.24, 0.10)
        } else {
            (0.26, 0.12)
        };
        let c1 = mix_rgb(base, self.ambient_rgb, hi);
        let c2 = mix_rgb(base, self.ambient_rgb, lo);
        linear_gradient(
            135.0,
            linear_color_stop(rgba_u8(c1[0], c1[1], c1[2], alpha), 0.0),
            linear_color_stop(rgba_u8(c2[0], c2[1], c2[2], alpha), 1.0),
        )
    }

    /// Variante plus claire et aérienne pour la barre de navigation basse mobile (capsule + loupe) :
    /// 1 seul quad GPU, légère nuance mono-couleur et bordures 100 % uniformes.
    pub fn floating_nav_background(&self, ambient_enabled: bool) -> Background {
        if !ambient_enabled {
            return self.surface_elevated.into();
        }
        let base = self.surface_rgb;
        let alpha = (self.glass_alpha + 0.14).clamp(0.86, 0.97);
        let (hi, lo) = if self.is_dark {
            (0.14, 0.05)
        } else {
            (0.12, 0.05)
        };
        let c1 = mix_rgb(base, self.ambient_rgb, hi);
        let c2 = mix_rgb(base, self.ambient_rgb, lo);
        linear_gradient(
            135.0,
            linear_color_stop(rgba_u8(c1[0], c1[1], c1[2], alpha), 0.0),
            linear_color_stop(rgba_u8(c2[0], c2[1], c2[2], alpha), 1.0),
        )
    }

    /// Renvoie `(couleur_icône_et_texte, fond_pastille_douce)` pour une famille de page
    /// avec contraste WCAG AA >= 4,5:1 sur `surface` et `sidebar_bg`.
    pub fn family_colors(&self, family: PageFamily) -> (Hsla, Hsla) {
        let fg = match (family, self.is_dark) {
            (PageFamily::Home, _) => self.accent,
            // Ambre doré (Populaires / Plus écoutés)
            (PageFamily::MostPlayed, false) => rgba_u8(154, 91, 6, 1.0), // #9A5B06 (>5.2:1 sur blanc)
            (PageFamily::MostPlayed, true) => rgba_u8(246, 196, 83, 1.0), // #F6C453 (>11:1 sur noir)
            // Océan / Ardoise (Albums)
            (PageFamily::Albums, false) => rgba_u8(21, 94, 117, 1.0), // #155E75 (>7:1 sur blanc)
            (PageFamily::Albums, true) => rgba_u8(103, 212, 232, 1.0), // #67D4E8 (>10:1 sur noir)
            // Rose / Corail (Favoris)
            (PageFamily::Favorites, false) => rgba_u8(180, 52, 74, 1.0), // #B4344A (>5.9:1)
            (PageFamily::Favorites, true) => rgba_u8(244, 128, 146, 1.0), // #F48092 (>7.6:1)
            // Améthyste (Playlists)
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

/// Accents calibrés WCAG AA (>= 4.5:1 sur fond clair `#FDFBF7` et sur fond sombre `#111111`).
fn accent_colors_rgb(preset: AccentPreset, is_dark: bool) -> ([u8; 3], [u8; 3]) {
    match (preset, is_dark) {
        (AccentPreset::Caramel, false) => ([164, 88, 49], [255, 251, 247]),
        (AccentPreset::Caramel, true) => ([222, 154, 106], [20, 14, 10]),
        (AccentPreset::Champagne, false) => ([136, 98, 34], [255, 252, 246]),
        (AccentPreset::Champagne, true) => ([232, 196, 140], [18, 15, 10]),
        (AccentPreset::Sauge, false) => ([10, 95, 90], [247, 253, 252]), // Teal Clean Aperture #0A5F5A
        (AccentPreset::Sauge, true) => ([17, 181, 174], [7, 28, 27]),    // Teal sombre #11B5AE
        (AccentPreset::Ardoise, false) => ([49, 86, 126], [248, 251, 255]),
        (AccentPreset::Ardoise, true) => ([135, 180, 224], [12, 19, 28]),
        (AccentPreset::Prune, false) => ([124, 62, 98], [255, 248, 252]),
        (AccentPreset::Prune, true) => ([206, 146, 184], [24, 14, 21]),
        (AccentPreset::ThemeDefault, false) => ([164, 88, 49], [255, 251, 247]),
        (AccentPreset::ThemeDefault, true) => ([229, 192, 137], [18, 15, 10]),
    }
}
