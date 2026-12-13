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

/// Pochette carrée avec coins arrondis appliqués directement sur l'élément `img()` GPU.
pub fn artwork_box(
    artwork_path: Option<&PathBuf>,
    seed: &str,
    size_px: f32,
    radius_px: f32,
    palette: &ThemePalette,
) -> Div {
    let base = div()
        .size(px(size_px))
        .rounded(px(radius_px))
        .overflow_hidden()
        .flex_shrink_0()
        .border_1()
        .border_color(palette.border)
        .shadow(vec![BoxShadow {
            color: palette.shadow_color,
            offset: point(px(0.0), px(6.0)),
            blur_radius: px(16.0),
            spread_radius: px(0.0),
        }]);

    if let Some(path) = artwork_path
        && path.exists()
    {
        return base.child(
            img(path.clone())
                .size_full()
                .rounded(px((radius_px - 1.0).max(0.0)))
                .object_fit(ObjectFit::Cover),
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

/// Arrière-plan 100% opaque composé de la pochette floutée par flou gaussien + voile du thème.
/// Ne laisse jamais apparaître le bureau ou d'autres fenêtres derrière l'application.
pub fn blurred_backdrop_layer(
    blurred_path: Option<&PathBuf>,
    palette: &ThemePalette,
    veil: Hsla,
    show_blur: bool,
    window_rounding: f32,
) -> Div {
    let mut layer = div()
        .absolute()
        .inset_0()
        .rounded(px(window_rounding))
        .overflow_hidden()
        .bg(palette.window_bg);

    if show_blur {
        if let Some(path) = blurred_path
            && path.exists()
        {
            layer = layer.child(
                img(path.clone())
                    .size_full()
                    .rounded(px(window_rounding))
                    .object_fit(ObjectFit::Cover),
            );
        } else {
            layer = layer
                .child(
                    div().absolute().inset_0().bg(linear_gradient(
                        130.0,
                        linear_color_stop(palette.ambient_primary, 0.0),
                        linear_color_stop(palette.ambient_secondary, 1.0),
                    )),
                )
                .child(
                    div().absolute().inset_0().bg(linear_gradient(
                        315.0,
                        linear_color_stop(palette.ambient_secondary, 0.0),
                        linear_color_stop(palette.ambient_primary.opacity(0.0), 0.65),
                    )),
                );
        }

        // Voile coloré du thème au-dessus de l'image floutée pour une lisibilité irréprochable
        layer = layer.child(div().absolute().inset_0().bg(veil));
    }

    layer
}
