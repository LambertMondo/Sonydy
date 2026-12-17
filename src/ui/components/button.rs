use crate::theme::{rgba_u8, Radii, ThemePalette};
use gpui::{
    div, linear_color_stop, linear_gradient, prelude::*, px, svg, Animation, AnimationExt,
    AnyElement, Div, ElementId, Hsla, SharedString, Stateful, Svg,
};
use std::time::Duration;

pub fn icon_svg(path: &'static str, size_px: f32, color: Hsla) -> Svg {
    svg()
        .path(path)
        .size(px(size_px))
        .text_color(color)
        .flex_shrink_0()
}

/// Badge vectoriel officiel Sonydy (cohérent avec `assets/sonydy.svg`), net à toutes les tailles.
pub fn sonydy_brand_mark(size_px: f32, palette: &ThemePalette) -> Div {
    let radius = (size_px * 0.26).clamp(5.0, 18.0);
    div()
        .size(px(size_px))
        .rounded(px(radius))
        .flex_shrink_0()
        .bg(linear_gradient(
            135.0,
            linear_color_stop(rgba_u8(44, 39, 46, 1.0), 0.0),
            linear_color_stop(rgba_u8(15, 13, 17, 1.0), 1.0),
        ))
        .border_1()
        .border_color(palette.accent.opacity(0.65))
        .flex()
        .items_center()
        .justify_center()
        .child(icon_svg(
            "icons/logo.svg",
            size_px * 0.72,
            rgba_u8(245, 224, 198, 1.0),
        ))
}

/// Action principale unique par surface (aplat plein `accent`, règle CamerInd).
pub fn primary_button(
    id: impl Into<ElementId>,
    icon: Option<&'static str>,
    label: impl Into<SharedString>,
    palette: &ThemePalette,
) -> Stateful<gpui::Div> {
    let mut btn = div()
        .id(id)
        .flex()
        .items_center()
        .justify_center()
        .gap(px(7.0))
        .h(px(38.0))
        .px(px(16.0))
        .rounded(px(Radii::PILL))
        .bg(palette.accent)
        .text_color(palette.accent_contrast)
        .text_size(px(13.5))
        .font_weight(gpui::FontWeight::SEMIBOLD)
        .cursor_pointer()
        .hover(|s| s.opacity(0.90))
        .active(|s| s.opacity(0.80));

    if let Some(icon_path) = icon {
        btn = btn.child(icon_svg(icon_path, 15.0, palette.accent_contrast));
    }
    btn.child(label.into())
}

/// Action secondaire teintée (`ActionChoiceButton` CamerInd : fond accent 8–12 %, contour 38 %).
pub fn tinted_button(
    id: impl Into<ElementId>,
    icon: Option<&'static str>,
    label: impl Into<SharedString>,
    palette: &ThemePalette,
) -> Stateful<gpui::Div> {
    let hover_bg = palette.accent_soft;
    let border_hover = palette.accent;
    let mut btn = div()
        .id(id)
        .flex()
        .items_center()
        .justify_center()
        .gap(px(7.0))
        .h(px(38.0))
        .px(px(15.0))
        .rounded(px(Radii::PILL))
        .bg(palette.tinted_bg)
        .border_1()
        .border_color(palette.tinted_border)
        .text_color(palette.accent)
        .text_size(px(13.5))
        .font_weight(gpui::FontWeight::SEMIBOLD)
        .cursor_pointer()
        .hover(move |s| s.bg(hover_bg).border_color(border_hover))
        .active(|s| s.opacity(0.82));

    if let Some(icon_path) = icon {
        btn = btn.child(icon_svg(icon_path, 15.0, palette.accent));
    }
    btn.child(label.into())
}

/// Bouton neutre discret (retour, action tertiaire).
pub fn glass_button(
    id: impl Into<ElementId>,
    icon: Option<&'static str>,
    label: impl Into<SharedString>,
    palette: &ThemePalette,
) -> Stateful<gpui::Div> {
    let hover_bg = palette.surface_hover;
    let active_bg = palette.surface_active;
    let border_hover = palette.border_hover;
    let mut btn = div()
        .id(id)
        .flex()
        .items_center()
        .justify_center()
        .gap(px(7.0))
        .h(px(36.0))
        .px(px(14.0))
        .rounded(px(Radii::PILL))
        .bg(palette.surface)
        .border_1()
        .border_color(palette.border)
        .text_color(palette.text_primary)
        .text_size(px(13.2))
        .font_weight(gpui::FontWeight::MEDIUM)
        .cursor_pointer()
        .hover(move |s| s.bg(hover_bg).border_color(border_hover))
        .active(move |s| s.bg(active_bg));

    if let Some(icon_path) = icon {
        btn = btn.child(icon_svg(icon_path, 15.0, palette.text_primary));
    }
    btn.child(label.into())
}

/// Bouton destructif discret (Supprimer playlist — évite le style neutre dangereux).
pub fn danger_ghost_button(
    id: impl Into<ElementId>,
    icon: Option<&'static str>,
    label: impl Into<SharedString>,
    palette: &ThemePalette,
) -> Stateful<gpui::Div> {
    let danger_fg = if palette.is_dark {
        rgba_u8(244, 128, 124, 1.0)
    } else {
        rgba_u8(185, 48, 44, 1.0)
    };
    let danger_bg = danger_fg.opacity(if palette.is_dark { 0.14 } else { 0.08 });
    let danger_border = danger_fg.opacity(0.32);
    let danger_hover_bg = danger_fg.opacity(if palette.is_dark { 0.22 } else { 0.15 });
    let danger_hover_border = danger_fg.opacity(0.55);

    let mut btn = div()
        .id(id)
        .flex()
        .items_center()
        .justify_center()
        .gap(px(7.0))
        .h(px(36.0))
        .px(px(14.0))
        .rounded(px(Radii::PILL))
        .bg(danger_bg)
        .border_1()
        .border_color(danger_border)
        .text_color(danger_fg)
        .text_size(px(13.2))
        .font_weight(gpui::FontWeight::SEMIBOLD)
        .cursor_pointer()
        .hover(move |s| s.bg(danger_hover_bg).border_color(danger_hover_border))
        .active(|s| s.opacity(0.82));

    if let Some(icon_path) = icon {
        btn = btn.child(icon_svg(icon_path, 14.5, danger_fg));
    }
    btn.child(label.into())
}

/// Bouton destructif plein (confirmation de suppression dans modale).
pub fn danger_primary_button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
) -> Stateful<gpui::Div> {
    let bg = rgba_u8(205, 56, 52, 1.0);
    let fg = rgba_u8(255, 250, 248, 1.0);
    div()
        .id(id)
        .flex()
        .items_center()
        .justify_center()
        .h(px(38.0))
        .px(px(16.0))
        .rounded(px(Radii::PILL))
        .bg(bg)
        .text_color(fg)
        .text_size(px(13.5))
        .font_weight(gpui::FontWeight::SEMIBOLD)
        .cursor_pointer()
        .hover(|s| s.opacity(0.90))
        .active(|s| s.opacity(0.80))
        .child(label.into())
}

/// Micro-égaliseur 3 barres : animé en continu (boucle harmonique fluide) pendant la lecture,
/// posé et immobile (0 % CPU) en pause.
pub fn eq_bars(id: impl Into<ElementId>, is_playing: bool, color: Hsla) -> AnyElement {
    let build_bars = move |h1: f32, h2: f32, h3: f32| {
        div()
            .h(px(14.0))
            .flex()
            .items_end()
            .justify_center()
            .gap(px(2.0))
            .child(div().w(px(2.5)).h(px(h1)).rounded(px(1.5)).bg(color))
            .child(div().w(px(2.5)).h(px(h2)).rounded(px(1.5)).bg(color))
            .child(div().w(px(2.5)).h(px(h3)).rounded(px(1.5)).bg(color))
    };

    if !is_playing {
        return build_bars(4.0, 6.0, 4.5).into_any_element();
    }

    div()
        .h(px(14.0))
        .flex()
        .items_end()
        .justify_center()
        .with_animation(
            id,
            Animation::new(Duration::from_millis(880)).repeat(),
            move |container, t| {
                let phase = t * std::f32::consts::TAU;
                let h1 = 4.0 + 9.5 * (0.5 + 0.5 * phase.sin());
                let h2 = 4.5 + 9.5 * (0.5 + 0.5 * (phase * 2.0 + 1.1).sin());
                let h3 = 4.0 + 9.5 * (0.5 + 0.5 * (phase + 2.4).sin());
                container.child(build_bars(h1, h2, h3))
            },
        )
        .into_any_element()
}

/// Bouton texte léger (Annuler dans les modales — charte `AppDialogActions` CamerInd).
pub fn text_button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    palette: &ThemePalette,
) -> Stateful<gpui::Div> {
    let hover_bg = palette.surface_hover;
    div()
        .id(id)
        .flex()
        .items_center()
        .justify_center()
        .h(px(36.0))
        .px(px(14.0))
        .rounded(px(Radii::CONTROL))
        .text_color(palette.text_secondary)
        .text_size(px(13.5))
        .font_weight(gpui::FontWeight::MEDIUM)
        .cursor_pointer()
        .hover(move |s| s.bg(hover_bg))
        .child(label.into())
}

pub fn icon_button(
    id: impl Into<ElementId>,
    icon_path: &'static str,
    icon_size: f32,
    btn_size: f32,
    color: Hsla,
    palette: &ThemePalette,
) -> Stateful<gpui::Div> {
    let hover_bg = palette.surface_hover;
    div()
        .id(id)
        .size(px(btn_size))
        .rounded(px(Radii::PILL))
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .hover(move |s| s.bg(hover_bg))
        .child(icon_svg(icon_path, icon_size, color))
}

pub fn play_circle_button(
    id: impl Into<ElementId>,
    is_playing: bool,
    size_px: f32,
    palette: &ThemePalette,
) -> Stateful<gpui::Div> {
    let bg = palette.accent;
    let fg = palette.accent_contrast;
    let hover_bg = palette.accent.opacity(0.86);
    let hover_fg = palette.accent_contrast;
    let icon = if is_playing {
        "icons/pause.svg"
    } else {
        "icons/play.svg"
    };
    div()
        .id(id)
        .group("play-circle")
        .size(px(size_px))
        .rounded(px(Radii::PILL))
        .bg(bg)
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .hover(move |s| s.bg(hover_bg))
        .child(
            icon_svg(icon, size_px * 0.44, fg)
                .group_hover("play-circle", move |s| s.text_color(hover_fg)),
        )
}

pub fn toggle_switch(
    id: impl Into<ElementId>,
    checked: bool,
    palette: &ThemePalette,
) -> Stateful<gpui::Div> {
    let track_bg = if checked {
        palette.accent
    } else {
        palette.slider_track
    };
    let thumb_bg = if checked {
        palette.accent_contrast
    } else {
        palette.text_primary
    };
    div()
        .id(id)
        .w(px(44.0))
        .h(px(24.0))
        .p(px(3.0))
        .rounded(px(Radii::PILL))
        .bg(track_bg)
        .border_1()
        .border_color(if checked {
            palette.accent
        } else {
            palette.border
        })
        .flex()
        .items_center()
        .when(checked, |d| d.justify_end())
        .when(!checked, |d| d.justify_start())
        .cursor_pointer()
        .child(div().size(px(16.0)).rounded(px(Radii::PILL)).bg(thumb_bg))
}
