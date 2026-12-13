use crate::theme::ThemePalette;
use gpui::{div, point, prelude::*, px, BoxShadow, Div, SharedString};

pub fn glass_card(palette: &ThemePalette) -> Div {
    div()
        .relative()
        .bg(palette.surface)
        .border_1()
        .border_color(palette.border)
        .rounded(px(18.0))
        .shadow(vec![BoxShadow {
            color: palette.shadow_color,
            offset: point(px(0.0), px(8.0)),
            blur_radius: px(24.0),
            spread_radius: px(0.0),
        }])
        .child(
            div()
                .absolute()
                .top_0()
                .left(px(18.0))
                .right(px(18.0))
                .h(px(1.0))
                .bg(palette.specular),
        )
}

pub fn glass_elevated(palette: &ThemePalette) -> Div {
    div()
        .relative()
        .bg(palette.surface_elevated)
        .border_1()
        .border_color(palette.border_strong)
        .rounded(px(18.0))
        .shadow(vec![BoxShadow {
            color: palette.shadow_color,
            offset: point(px(0.0), px(14.0)),
            blur_radius: px(36.0),
            spread_radius: px(0.0),
        }])
        .child(
            div()
                .absolute()
                .top_0()
                .left(px(18.0))
                .right(px(18.0))
                .h(px(1.0))
                .bg(palette.specular),
        )
}

pub fn format_badge(label: impl Into<SharedString>, palette: &ThemePalette) -> Div {
    div()
        .px(px(8.0))
        .py(px(2.0))
        .rounded(px(6.0))
        .bg(palette.surface_subtle)
        .border_1()
        .border_color(palette.border)
        .text_size(px(11.0))
        .font_weight(gpui::FontWeight::SEMIBOLD)
        .text_color(palette.text_secondary)
        .child(label.into())
}

pub fn accent_badge(label: impl Into<SharedString>, palette: &ThemePalette) -> Div {
    div()
        .px(px(10.0))
        .py(px(3.0))
        .rounded(px(999.0))
        .bg(palette.accent_soft)
        .text_size(px(12.0))
        .font_weight(gpui::FontWeight::SEMIBOLD)
        .text_color(palette.accent)
        .child(label.into())
}
