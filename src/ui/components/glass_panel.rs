use crate::theme::{PageFamily, Radii, ThemePalette};
use gpui::{div, point, prelude::*, px, BoxShadow, Div, SharedString};

/// Clean content card: solid fill, thin 1 px border, `Radii::CARD` (12 px) radius,
/// no shadow in OLED black (borders only).
pub fn glass_card(palette: &ThemePalette) -> Div {
    let mut card = div()
        .relative()
        .bg(palette.surface)
        .border_1()
        .border_color(palette.border)
        .rounded(px(Radii::CARD));

    if !palette.no_shadows {
        card = card.shadow(vec![BoxShadow {
            color: palette.shadow_color,
            offset: point(px(0.0), px(2.0)),
            blur_radius: px(10.0),
            spread_radius: px(0.0),
        }]);
    }
    card
}

/// Floating glass chrome (player dock, mobile bar, cover pill, toasts and dialogs;
/// never content cards).
pub fn glass_elevated(palette: &ThemePalette) -> Div {
    let mut chrome = div()
        .relative()
        .bg(palette.surface_elevated)
        .border_1()
        .border_color(palette.border_strong)
        .rounded(px(Radii::PANEL));

    if !palette.no_shadows {
        chrome = chrome.shadow(vec![BoxShadow {
            color: palette.shadow_color,
            offset: point(px(0.0), px(8.0)),
            blur_radius: px(24.0),
            spread_radius: px(0.0),
        }]);
    }
    chrome
}

/// Settings/choice group: one bordered frame (`Radii::CARD`),
/// uniform rows split by 1 px dividers.
pub fn choice_group(palette: &ThemePalette) -> Div {
    div()
        .w_full()
        .bg(palette.surface)
        .border_1()
        .border_color(palette.border)
        .rounded(px(Radii::CARD))
        .overflow_hidden()
        .flex()
        .flex_col()
}

pub fn format_badge(label: impl Into<SharedString>, palette: &ThemePalette) -> Div {
    div()
        .px(px(8.0))
        .py(px(2.5))
        .rounded(px(Radii::CONTROL))
        .bg(palette.surface_subtle)
        .border_1()
        .border_color(palette.border)
        .text_size(px(11.0))
        .font_weight(gpui::FontWeight::SEMIBOLD)
        .text_color(palette.text_secondary)
        .child(label.into())
}

pub fn family_badge(
    label: impl Into<SharedString>,
    family: PageFamily,
    palette: &ThemePalette,
) -> Div {
    let (fg, bg) = palette.family_colors(family);
    div()
        .px(px(9.0))
        .py(px(2.5))
        .rounded(px(Radii::PILL))
        .bg(bg)
        .text_size(px(11.5))
        .font_weight(gpui::FontWeight::SEMIBOLD)
        .text_color(fg)
        .child(label.into())
}
