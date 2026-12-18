use crate::theme::{rgba_u8, Radii, ThemePalette};
use gpui::{
    div, linear_color_stop, linear_gradient, prelude::*, px, svg, AnyElement, AnyView, App,
    Context, Div, ElementId, Hsla, Render, SharedString, Stateful, Svg, Window,
};

/// Small text bubble shown on hover: a full title, or the name of an icon button.
pub struct Tip(SharedString, ThemePalette);

impl Render for Tip {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .max_w(px(360.0))
            .px(px(10.0))
            .py(px(6.0))
            .rounded(px(Radii::CONTROL))
            .border_1()
            .border_color(self.1.border)
            .bg(Hsla {
                a: 1.0,
                ..self.1.surface_elevated
            })
            .text_size(px(12.0))
            .text_color(self.1.text_primary)
            .child(self.0.clone())
    }
}

/// Builder for `.tooltip(...)`.
pub fn tip(
    text: impl Into<SharedString>,
    palette: &ThemePalette,
) -> impl Fn(&mut Window, &mut App) -> AnyView + 'static {
    let text = text.into();
    let palette = *palette;
    move |_, cx| cx.new(|_| Tip(text.clone(), palette)).into()
}

pub fn icon_svg(path: &'static str, size_px: f32, color: Hsla) -> Svg {
    svg()
        .path(path)
        .size(px(size_px))
        .text_color(color)
        .flex_shrink_0()
}

/// Official Sonydy vector badge (matches `assets/sonydy.svg`), crisp at any size.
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

/// The single primary action of a surface (solid `accent` fill).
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

/// Tinted secondary action (accent fill 8–12 %, border 38 %).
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

/// Subtle neutral button (back, tertiary action).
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

/// Subtle destructive button (e.g. delete playlist).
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

/// Solid destructive button (delete confirmation in dialogs).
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

const HEIGHTS: [f32; 4] = [8., 17., 12., 20.];

fn equalizer_scale(seconds: f32, index: f32) -> f32 {
    let max = HEIGHTS[index as usize];
    let phase = seconds * std::f32::consts::TAU / 1.04 + index * 1.1;
    (4. + (max - 4.) * (0.5 + 0.5 * phase.cos())) / max
}

#[test]
fn equalizer_keeps_original_period_and_amplitudes() {
    for (i, height) in HEIGHTS.into_iter().enumerate() {
        for step in 0..104 {
            let time = step as f32 / 100.;
            let scale = equalizer_scale(time, i as f32);
            assert!((4.0..=height).contains(&(height * scale)));
            assert!((equalizer_scale(time + 1.04, i as f32) - scale).abs() < 0.00001);
        }
    }
}

/// The four bars keep the same footprint; only their painted height moves while playing.
pub fn eq_bars(id: impl Into<ElementId>, is_playing: bool, color: Hsla) -> AnyElement {
    div()
        .id(id)
        .w(px(18.))
        .h(px(20.))
        .child(
            gpui::canvas(
                |_, _, _| (),
                move |bounds, _, window, _| {
                    for (i, height) in HEIGHTS.into_iter().enumerate() {
                        let origin = bounds.origin
                            + gpui::point(px(i as f32 * 5.), px((20. - height) * 0.5));
                        let rect = gpui::Bounds::new(origin, gpui::size(px(3.), px(height)));
                        let bar = gpui::fill(rect, color).corner_radii(px(1.5));
                        if is_playing {
                            window.paint_animated_height(bar, i as f32, equalizer_scale);
                        } else {
                            window.paint_quad(bar);
                        }
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}

/// Light text button (Cancel in dialogs).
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
