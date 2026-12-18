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
        ([236, 212, 186], [176, 118, 84]),  // Ivory & caramel
        ([42, 52, 78], [22, 26, 40]),       // Indigo nocturne
        ([192, 214, 200], [92, 134, 114]),  // Sage glass
        ([222, 192, 164], [148, 84, 56]),   // Porcelain dunes
        ([68, 46, 62], [38, 28, 38]),       // Dark velvet
        ([198, 210, 222], [102, 126, 150]), // Alpine mist
    ];
    let (a, b) = PRESETS[(hash as usize) % PRESETS.len()];
    (
        rgba_u8(a[0], a[1], a[2], 1.0),
        rgba_u8(b[0], b[1], b[2], 1.0),
    )
}

/// Square 1:1 cover with crisp GPU rounded corners (pre-cropped image + `ObjectFit::Fill`),
/// picking the light 144×144 thumbnail or the 400×400 cover.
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

/// Variant with an explicit texture level (`use_large`), so a cover can animate its size
/// at 60 FPS without swapping `_th` and `_sq` mid-animation.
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

/// Open-player variant with a colored ambient shadow halo
/// pulsing with the music (`pulse` in `[0.0 ..= 1.0]`).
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
        // The background carries the motion; the cover shadow stays subtle.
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

/// The blur is computed once per cover; audio blends the two zoom levels.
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
            let Some(layers) = textures.layers(expanded, beat) else { return d };
            let mut layer = d;
            for (texture, opacity) in layers {
                if opacity == 0. {
                    continue;
                }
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
            let veil = if expanded {
                linear_gradient(
                    180.,
                    linear_color_stop(bg.opacity(0.), 0.32),
                    linear_color_stop(bg.opacity(0.68), 0.72),
                )
            } else {
                linear_gradient(
                    180.,
                    linear_color_stop(bg.opacity(0.), 0.),
                    linear_color_stop(bg, 0.92),
                )
            };
            layer.child(
                div()
                    .absolute()
                    .inset_0()
                    .rounded_t(px(radius))
                    .when(expanded, |d| d.rounded_b(px(radius)))
                    .bg(veil),
            )
        })
}
