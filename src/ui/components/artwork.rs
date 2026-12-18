use crate::library::artwork::resolve_display_artwork;
use crate::theme::{ThemePalette, rgba_u8};
use crate::ui::components::button::icon_svg;
use gpui::{
    BoxShadow, Div, Hsla, ObjectFit, div, img, linear_color_stop, linear_gradient, point,
    prelude::*, px,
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
    artwork_box_with_tier(
        artwork_path,
        seed,
        size_px,
        radius_px,
        size_px > 190.0,
        palette,
    )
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
        // Le mouvement est porté par le fond. L’ombre de la pochette reste discrète.
        if !palette.no_shadows {
            base = base.shadow(vec![
                BoxShadow {
                    color: rgba_u8(0, 0, 0, 0.24),
                    offset: point(px(0.), px(10.)),
                    blur_radius: px(25.),
                    spread_radius: px(0.),
                },
                BoxShadow {
                    color: rgba_u8(ar, ag, ab, 0.08 * p),
                    offset: point(px(0.), px(0.)),
                    blur_radius: px(18.),
                    spread_radius: px(0.),
                },
            ]);
        }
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
        let key = gpui::hash(&gpui::Resource::Path(std::sync::Arc::from(
            resolved.as_path(),
        )));
        return base
            .on_children_prepainted(move |children, window, cx| {
                if let Some(&area) = children.first()
                    && area.bottom() > window.viewport_size().height - px(230.)
                    && let Some(root) = window.root::<crate::app::SonydyApp>().flatten()
                {
                    let cache = root.read(cx).image_cache.clone();
                    if cache.read(cx).frost.collecting {
                        cache.update(cx, |cache, _| cache.frost.sources.push((area, key)));
                    }
                }
            })
            .child(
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

/// Le flou est calculé une fois par pochette. Le son module son opacité et la hauteur du fondu.
pub fn halo(app: &crate::app::SonydyApp, palette: &ThemePalette) -> Div {
    backdrop(app, palette, 19., false)
}

pub fn backdrop(
    app: &crate::app::SonydyApp,
    palette: &ThemePalette,
    radius: f32,
    expanded: bool,
) -> Div {
    let bg = palette.surface;
    let beat = app.visual_beat.clamp(0., 1.);
    div()
        .absolute()
        .inset_0()
        .rounded_t(px(radius))
        .when(expanded, |d| d.rounded_b(px(radius)))
        .bg(bg)
        .when_some(app.halo.textures.as_ref(), |d, textures| {
            let mut layer = d;
            for (texture, opacity) in textures.panel(beat) {
                layer = layer.child(
                    img(texture)
                        .absolute()
                        .inset_0()
                        .size_full()
                        .rounded_t(px(radius))
                        .when(expanded, |i| i.rounded_b(px(radius)))
                        .object_fit(ObjectFit::Fill)
                        .opacity(opacity),
                );
            }
            layer.child(
                div()
                    .absolute()
                    .inset_0()
                    .rounded_t(px(radius))
                    .when(expanded, |d| d.rounded_b(px(radius)))
                    .bg(linear_gradient(
                        180.,
                        linear_color_stop(bg.opacity(if expanded { 0.048 } else { 0. }), 0.),
                        linear_color_stop(bg, if expanded { 1. } else { 0.92 }),
                    )),
            )
        })
}
