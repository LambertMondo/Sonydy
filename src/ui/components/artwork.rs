use crate::library::artwork::resolve_display_artwork;
use crate::theme::{rgba_u8, ThemePalette};
use crate::ui::components::button::icon_svg;
use gpui::{
    div, img, linear_color_stop, linear_gradient, point, prelude::*, px, BoxShadow, Div, Hsla,
    ObjectFit,
};
use std::path::PathBuf;

fn fallback_gradient_for_seed(seed: &str) -> (Hsla, Hsla) {
    let mut hash: u64 = 0xcbf29ce484222325;
    for b in seed.bytes() {
        hash ^= b as u64;
        hash = hash.wrapping_mul(0x100000001b3);
    }
    const PRESETS: [([u8; 3], [u8; 3]); 6] = [
        ([236, 212, 186], [176, 118, 84]),  // Ivoire & caramel
        ([42, 52, 78], [22, 26, 40]),       // Nocturne indigo
        ([192, 214, 200], [92, 134, 114]),  // Sauge verre
        ([222, 192, 164], [148, 84, 56]),   // Dunes porcelaine
        ([68, 46, 62], [38, 28, 38]),       // Velours sombre
        ([198, 210, 222], [102, 126, 150]), // Brume alpine
    ];
    let (a, b) = PRESETS[(hash as usize) % PRESETS.len()];
    (
        rgba_u8(a[0], a[1], a[2], 1.0),
        rgba_u8(b[0], b[1], b[2], 1.0),
    )
}

/// Pochette carrée 1:1 avec coins arrondis GPU nets (`ObjectFit::Fill` sur image déjà
/// recadrée 1:1 → `quad_sdf` arrondit exactement les 4 coins visibles) et choix automatique
/// entre miniature légère (144×144) et grande pochette (400×400).
pub fn artwork_box(
    artwork_path: Option<&PathBuf>,
    seed: &str,
    size_px: f32,
    radius_px: f32,
    palette: &ThemePalette,
) -> Div {
    artwork_box_with_tier(artwork_path, seed, size_px, radius_px, size_px > 190.0, palette)
}

/// Variante à niveau de texture explicite (`use_large`) pour animer la taille d'une pochette
/// en continu (60 FPS) sans basculer entre miniature `_th` et grande image `_sq` en cours d'animation.
pub fn artwork_box_with_tier(
    artwork_path: Option<&PathBuf>,
    seed: &str,
    size_px: f32,
    radius_px: f32,
    use_large: bool,
    palette: &ThemePalette,
) -> Div {
    artwork_box_pulsing(
        artwork_path,
        seed,
        size_px,
        radius_px,
        use_large,
        None,
        0.0,
        palette,
    )
}

/// Variante dédiée au lecteur agrandi avec halo d'ombre ambiant coloré (issu de la pochette)
/// pulsant au rythme temps réel de la musique (`pulse` dans `[0.0 ..= 1.0]`).
#[allow(clippy::too_many_arguments)]
pub fn artwork_box_pulsing(
    artwork_path: Option<&PathBuf>,
    seed: &str,
    size_px: f32,
    radius_px: f32,
    use_large: bool,
    ambient_rgb: Option<[u8; 3]>,
    pulse: f32,
    palette: &ThemePalette,
) -> Div {
    let inner_r = (radius_px - 1.0).max(0.0);
    let p = pulse.clamp(0.0, 1.0);
    let mut base = div()
        .size(px(size_px))
        .rounded(px(radius_px))
        .overflow_hidden()
        .flex_shrink_0()
        .border_1()
        .border_color(palette.border);

    if let Some([ar, ag, ab]) = ambient_rgb {
        // La pochette reste 100 % immobile et rigide ; seul son halo coloré ambiant
        // pulse tout autour au rythme des sous-basses (35–135 Hz).
        let glow_alpha = if palette.is_dark {
            0.26 + p * 0.44
        } else {
            0.20 + p * 0.38
        };
        let glow_blur = 18.0 + p * 34.0;
        let glow_spread = 1.0 + p * 11.0;
        let mut shadows = vec![BoxShadow {
            color: rgba_u8(ar, ag, ab, glow_alpha),
            offset: point(px(0.0), px(4.0)),
            blur_radius: px(glow_blur),
            spread_radius: px(glow_spread),
        }];
        if !palette.no_shadows {
            shadows.push(BoxShadow {
                color: rgba_u8(
                    0,
                    0,
                    0,
                    if palette.is_dark { 0.30 } else { 0.14 + p * 0.06 },
                ),
                offset: point(px(0.0), px(10.0)),
                blur_radius: px(24.0 + p * 8.0),
                spread_radius: px(0.0),
            });
        }
        base = base.shadow(shadows);
    } else if !palette.no_shadows {
        base = base.shadow(vec![BoxShadow {
            color: palette.shadow_color,
            offset: point(px(0.0), px(4.0)),
            blur_radius: px(12.0),
            spread_radius: px(0.0),
        }]);
    }

    if let Some(raw_path) = artwork_path
        && let Some(resolved) = resolve_display_artwork(raw_path, use_large)
    {
        return base.child(
            img(resolved)
                .size_full()
                .rounded(px(inner_r))
                .object_fit(ObjectFit::Fill),
        );
    }

    let (c1, c2) = fallback_gradient_for_seed(seed);
    base.bg(linear_gradient(
        135.0,
        linear_color_stop(c1, 0.0),
        linear_color_stop(c2, 1.0),
    ))
    .flex()
    .items_center()
    .justify_center()
    .child(icon_svg(
        "icons/music-note.svg",
        (size_px * 0.34).clamp(16.0, 56.0),
        rgba_u8(255, 252, 246, 0.85),
    ))
}

/// Couche floutée identique à la vue *En cours de lecture* (`_blur2.jpg` + `now_playing_veil`),
/// réutilisée sur le lecteur flottant afin d'offrir exactement la même répartition chromatique
/// sans aucune texture supplémentaire en mémoire.
pub fn ambient_chrome_layer(
    blurred_path: Option<&PathBuf>,
    inner_radius: f32,
    enabled: bool,
    palette: &ThemePalette,
) -> Option<Div> {
    if !enabled {
        return None;
    }
    Some(blurred_backdrop_layer(
        blurred_path,
        palette,
        palette.now_playing_veil,
        true,
        inner_radius.max(0.0),
    ))
}

/// Variante plus claire et aérienne pour la barre de navigation basse mobile (capsule + loupe) :
/// conserve une légère nuance issue de la pochette sans absorber 100 % de sa saturation.
pub fn ambient_nav_chrome_layer(
    blurred_path: Option<&PathBuf>,
    inner_radius: f32,
    enabled: bool,
    palette: &ThemePalette,
) -> Option<Div> {
    if !enabled {
        return None;
    }
    let lighter_veil = if palette.is_dark {
        palette.surface_elevated.opacity(0.76)
    } else {
        rgba_u8(254, 252, 248, 0.80)
    };
    Some(blurred_backdrop_layer(
        blurred_path,
        palette,
        lighter_veil,
        true,
        inner_radius.max(0.0),
    ))
}

/// Arrière-plan 100% opaque composé de la pochette floutée par flou gaussien + voile du thème.
/// Tous les calques reçoivent explicitement `.rounded(px(window_rounding))` et `ObjectFit::Fill`
/// afin qu'aucune pointe rectangulaire ne dépasse jamais des coins arrondis de la fenêtre.
pub fn blurred_backdrop_layer(
    blurred_path: Option<&PathBuf>,
    palette: &ThemePalette,
    veil: Hsla,
    show_blur: bool,
    window_rounding: f32,
) -> Div {
    let r = px(window_rounding);
    let mut layer = div()
        .absolute()
        .inset_0()
        .rounded(r)
        .overflow_hidden()
        .bg(palette.window_bg);

    if show_blur {
        if let Some(path) = blurred_path
            && path.exists()
        {
            // `.absolute().inset_0()` garantit que l'image épouse exactement les dimensions
            // du conteneur (même sur une capsule très large 330×60) afin que `quad_sdf`
            // arrondisse les 4 coins sans jamais dépasser en bas.
            layer = layer.child(
                img(path.clone())
                    .absolute()
                    .inset_0()
                    .size_full()
                    .rounded(r)
                    .object_fit(ObjectFit::Fill),
            );
        } else {
            layer = layer
                .child(
                    div().absolute().inset_0().rounded(r).bg(linear_gradient(
                        130.0,
                        linear_color_stop(palette.ambient_primary, 0.0),
                        linear_color_stop(palette.ambient_secondary, 1.0),
                    )),
                )
                .child(
                    div().absolute().inset_0().rounded(r).bg(linear_gradient(
                        315.0,
                        linear_color_stop(palette.ambient_secondary, 0.0),
                        linear_color_stop(palette.ambient_primary.opacity(0.0), 0.65),
                    )),
                );
        }

        // Voile coloré du thème arrondi au même rayon pour préserver des coins parfaits
        if veil.a > 0.001 {
            layer = layer.child(div().absolute().inset_0().rounded(r).bg(veil));
        }
    }

    layer
}
