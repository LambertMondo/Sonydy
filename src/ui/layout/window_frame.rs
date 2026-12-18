use crate::app::{ActiveView, SonydyApp};
use crate::theme::{rgba_u8, Radii, ThemePalette};
use crate::ui::components::button::{icon_svg, sonydy_brand_mark};
use gpui::{
    canvas, div, point, prelude::*, px, transparent_black, Bounds, BoxShadow, Context, CursorStyle,
    Decorations, HitboxBehavior, IntoElement, MouseButton, Pixels, Point, ResizeEdge, Size, Window,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LayoutMode {
    /// Very wide window (>= 981 px): player in the left corner, queue below
    Wide,
    /// Classic desktop window (880..981 px)
    Desktop,
    /// Medium / tablet window (600..880 px)
    Tablet,
    /// Compact window / light mobile layout (< 600 px)
    Mobile,
}

impl LayoutMode {
    pub fn from_width(width: Pixels) -> Self {
        let w = f32::from(width);
        if w < 600.0 {
            LayoutMode::Mobile
        } else if w < 880.0 {
            LayoutMode::Tablet
        } else if w < 981.0 {
            LayoutMode::Desktop
        } else {
            LayoutMode::Wide
        }
    }

    #[inline]
    pub fn is_desktop_like(self) -> bool {
        matches!(self, Self::Desktop | Self::Wide)
    }

    #[inline]
    pub fn is_wide(self) -> bool {
        self == Self::Wide
    }
}

pub const WINDOW_ROUNDING: f32 = 20.0;
const SHADOW_INSET: f32 = 14.0;

pub fn resize_edge(pos: Point<Pixels>, inset: Pixels, size: Size<Pixels>) -> Option<ResizeEdge> {
    let margin = inset + px(4.0);
    let left = pos.x < margin;
    let right = pos.x > size.width - margin;
    let top = pos.y < margin;
    let bottom = pos.y > size.height - margin;

    match (top, bottom, left, right) {
        (true, _, true, _) => Some(ResizeEdge::TopLeft),
        (true, _, _, true) => Some(ResizeEdge::TopRight),
        (_, true, true, _) => Some(ResizeEdge::BottomLeft),
        (_, true, _, true) => Some(ResizeEdge::BottomRight),
        (true, _, _, _) => Some(ResizeEdge::Top),
        (_, true, _, _) => Some(ResizeEdge::Bottom),
        (_, _, true, _) => Some(ResizeEdge::Left),
        (_, _, _, true) => Some(ResizeEdge::Right),
        _ => None,
    }
}

pub fn effective_window_rounding(window: &Window) -> f32 {
    match window.window_decorations() {
        Decorations::Server => 0.0,
        Decorations::Client { tiling } => {
            if tiling.is_tiled() || window.is_maximized() {
                0.0
            } else {
                WINDOW_ROUNDING
            }
        }
    }
}

pub fn inner_window_rounding(window: &Window) -> f32 {
    (effective_window_rounding(window) - 1.0).max(0.0)
}

/// Rounded, shadowed CSD frame, resizable from all 8 edges and corners.
pub fn wrap_in_window_frame<T: IntoElement>(
    content: T,
    palette: &ThemePalette,
    window: &mut Window,
) -> impl IntoElement + use<T> {
    let decorations = window.window_decorations();
    let shadow_size = px(SHADOW_INSET);
    let effective_rounding = effective_window_rounding(window);
    let use_rounding = effective_rounding > 0.0;

    if let Decorations::Client { .. } = decorations {
        if use_rounding {
            window.set_client_inset(shadow_size);
        } else {
            window.set_client_inset(px(0.0));
        }
    }

    let rounding = px(effective_rounding);
    let border_color = palette.border_strong;
    let frame_shadow = rgba_u8(0, 0, 0, if palette.is_dark { 0.55 } else { 0.24 });

    let outer = div()
        .id("window-csd-backdrop")
        .size_full()
        .bg(transparent_black())
        .map(|d| match decorations {
            Decorations::Server => d,
            Decorations::Client { tiling } => {
                let is_max = window.is_maximized();
                d.when(!is_max, |d| {
                    d.child(
                        canvas(
                            |_bounds, window, _cx| {
                                window.insert_hitbox(
                                    Bounds::new(point(px(0.0), px(0.0)), window.viewport_size()),
                                    HitboxBehavior::Normal,
                                )
                            },
                            move |_bounds, hitbox, window, _cx| {
                                let mouse = window.mouse_position();
                                let sz = window.viewport_size();
                                let Some(edge) = resize_edge(mouse, shadow_size, sz) else {
                                    return;
                                };
                                window.set_cursor_style(
                                    match edge {
                                        ResizeEdge::Top | ResizeEdge::Bottom => {
                                            CursorStyle::ResizeUpDown
                                        }
                                        ResizeEdge::Left | ResizeEdge::Right => {
                                            CursorStyle::ResizeLeftRight
                                        }
                                        ResizeEdge::TopLeft | ResizeEdge::BottomRight => {
                                            CursorStyle::ResizeUpLeftDownRight
                                        }
                                        ResizeEdge::TopRight | ResizeEdge::BottomLeft => {
                                            CursorStyle::ResizeUpRightDownLeft
                                        }
                                    },
                                    &hitbox,
                                );
                            },
                        )
                        .size_full()
                        .absolute(),
                    )
                    .when(!tiling.top, |d| d.pt(shadow_size))
                    .when(!tiling.bottom, |d| d.pb(shadow_size))
                    .when(!tiling.left, |d| d.pl(shadow_size))
                    .when(!tiling.right, |d| d.pr(shadow_size))
                    .on_mouse_move(|_ev, window, _cx| {
                        window.refresh();
                    })
                    .on_mouse_down(
                        MouseButton::Left,
                        move |ev, window, _cx| {
                            let sz = window.viewport_size();
                            if let Some(edge) = resize_edge(ev.position, shadow_size, sz) {
                                window.start_window_resize(edge);
                            }
                        },
                    )
                })
            }
        })
        .child(
            div()
                .relative()
                .size_full()
                .cursor(CursorStyle::Arrow)
                .bg(palette.window_bg)
                .overflow_hidden()
                .on_mouse_move(|_ev, _, cx| {
                    cx.stop_propagation();
                })
                .when(use_rounding, |d| {
                    d.rounded(rounding)
                        .border_1()
                        .border_b(px(0.5))
                        .border_r(px(0.5))
                        .border_color(border_color)
                        .shadow(vec![BoxShadow {
                            color: frame_shadow,
                            offset: point(px(0.0), px(1.5)),
                            blur_radius: px(6.5),
                            spread_radius: px(0.0),
                        }])
                })
                .child(content),
        );

    outer
}

/// Custom draggable title bar (click to move, double-click to maximize,
/// right-click for the window menu, compact/desktop toggle + window buttons).
pub fn render_titlebar(
    app: &SonydyApp,
    layout: LayoutMode,
    available_width: f32,
    top_rounding: f32,
    palette: &ThemePalette,
    cx: &mut Context<SonydyApp>,
) -> impl IntoElement {
    let hover_bg = palette.surface_hover;
    let close_hover = rgba_u8(215, 72, 68, 0.88);
    let close_hover_fg = rgba_u8(255, 250, 248, 1.0);

    let title_label = app.titlebar_breadcrumb();
    let text_primary = palette.text_primary;

    let control_ink = if layout == LayoutMode::Mobile {
        text_primary
    } else {
        palette.text_secondary
    };
    let titlebar_bg = if app.now_playing_open && layout == LayoutMode::Mobile {
        // On mobile without a left rail, the top bar blends into the player's blur
        transparent_black()
    } else if app.settings.ambient_glow {
        palette.titlebar_bg
    } else {
        palette.titlebar_bg.opacity(1.0)
    };

    div()
        .id("sonydy-titlebar")
        .relative()
        .w_full()
        .h(px(if layout.is_wide() { 68. } else { 40. }))
        .flex_shrink_0()
        .px(px(12.0))
        .rounded_t(px(top_rounding))
        .bg(titlebar_bg)
        .when(!app.now_playing_open && layout == LayoutMode::Mobile, |d| {
            d.border_b_1().border_color(palette.border)
        })
        .flex()
        .items_center()
        .justify_between()
        .gap(px(10.0))
        // Drag area: left click moves (double-click maximizes), right click opens the window menu
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(|this, _, window, cx| {
                cx.stop_propagation();
                this.handle_titlebar_mouse_down(window);
            }),
        )
        .on_mouse_down(MouseButton::Right, |ev, window, cx| {
            cx.stop_propagation();
            window.show_window_menu(ev.position);
        })
        // Left: official logo + Sonydy name
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .child(sonydy_brand_mark(
                    if layout.is_wide() { 31. } else { 22. },
                    palette,
                ))
                .child(
                    div()
                        .text_size(px(if layout.is_wide() { 21. } else { 13.5 }))
                        .font_weight(gpui::FontWeight::EXTRA_BOLD)
                        .text_color(palette.text_primary)
                        .child("sonydy"),
                )
                // The open player keeps the same short header at every width.
                .when(
                    app.settings.onboarding_complete
                        && layout != LayoutMode::Mobile
                        && (!layout.is_wide() || app.now_playing_open),
                    |d| {
                        d.child(
                            div()
                                .text_size(px(if layout.is_wide() { 15. } else { 12. }))
                                .text_color(palette.text_muted)
                                .child(format!("·  {title_label}")),
                        )
                    },
                ),
        )
        .when(
            app.settings.onboarding_complete && layout.is_wide() && !app.now_playing_open,
            |d| d.child(osmose_navigation(app, available_width < 1190., palette, cx)),
        )
        // Free draggable center area
        .child(div().flex_1().h_full())
        .when(
            app.settings.onboarding_complete && layout.is_wide() && !app.now_playing_open,
            |d| {
                d.child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(10.))
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .child(
                            div()
                                .w(px(if available_width < 1190. { 132. } else { 170. }))
                                .child(super::sidebar::render_search_field(
                                    app, palette, false, cx,
                                )),
                        )
                        .child(theme_switch(app, palette, cx)),
                )
            },
        )
        // Right: Settings (mobile) + compact/desktop toggle + minimize / maximize / close
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(4.0))
                .on_mouse_down(MouseButton::Left, |_, _, cx| {
                    cx.stop_propagation();
                })
                .when(app.settings.onboarding_complete && layout != LayoutMode::Mobile, |d| {
                    let shortcuts_open = app.modal == crate::app::ModalState::Shortcuts;
                    d.child(
                        div()
                            .id("win-shortcuts")
                            .size(px(28.0))
                            .rounded(px(Radii::CONTROL))
                            .when(shortcuts_open, |d| d.bg(palette.accent_soft))
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor_pointer()
                            .hover(move |s| s.bg(hover_bg))
                            .on_click(cx.listener(|this, _, _, cx| {
                                cx.stop_propagation();
                                this.open_shortcuts_modal();
                                cx.notify();
                            }))
                            .child(icon_svg(
                                "icons/help.svg",
                                14.0,
                                if shortcuts_open {
                                    palette.accent
                                } else {
                                    control_ink
                                },
                            )),
                    )
                })
                .when(app.settings.onboarding_complete && (layout == LayoutMode::Mobile || layout.is_wide()), |d| {
                    let on_settings =
                        app.search_query.is_empty() && app.active_view == ActiveView::Settings;
                    d.child(
                        div()
                            .id("win-mobile-settings")
                            .size(px(28.0))
                            .rounded(px(Radii::CONTROL))
                            .when(on_settings, |d| d.bg(palette.accent_soft))
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor_pointer()
                            .hover(move |s| s.bg(hover_bg))
                            .on_click(cx.listener(|this, _, _, cx| {
                                cx.stop_propagation();
                                this.now_playing_open = false;
                                this.mobile_search_open = false;
                                this.navigate(ActiveView::Settings);
                                cx.notify();
                            }))
                            .child(icon_svg(
                                "icons/settings.svg",
                                14.5,
                                if on_settings {
                                    palette.accent
                                } else {
                                    control_ink
                                },
                            )),
                    )
                })
                .child(
                    div()
                        .id("win-toggle-compact")
                        .group("tb-mini")
                        .h(px(26.0))
                        .px(px(9.0))
                        .rounded(px(Radii::CONTROL))
                        .bg(if layout == LayoutMode::Mobile {
                            palette.accent_soft
                        } else {
                            palette.surface_subtle
                        })
                        .border_1()
                        .border_color(if layout == LayoutMode::Mobile {
                            palette.accent
                        } else {
                            palette.border
                        })
                        .flex()
                        .items_center()
                        .gap(px(5.0))
                        .cursor_pointer()
                        .hover(move |s| s.bg(hover_bg))
                        .on_click(cx.listener(|this, _, window, cx| {
                            cx.stop_propagation();
                            this.toggle_compact_window(window);
                            cx.notify();
                        }))
                        .child(
                            icon_svg(
                                "icons/compact.svg",
                                13.5,
                                if layout == LayoutMode::Mobile {
                                    palette.accent
                                } else {
                                    control_ink
                                },
                            )
                            .when(layout != LayoutMode::Mobile, |s| {
                                s.group_hover("tb-mini", move |st| st.text_color(text_primary))
                            }),
                        )
                        .when(layout.is_desktop_like(), |d| {
                            d.child(
                                div()
                                    .text_size(px(11.5))
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_color(control_ink)
                                    .group_hover("tb-mini", move |st| st.text_color(text_primary))
                                    .child("Mini"),
                            )
                        }),
                )
                .child(
                    div()
                        .id("win-minimize")
                        .size(px(28.0))
                        .rounded(px(8.0))
                        .flex()
                        .items_center()
                        .justify_center()
                        .cursor_pointer()
                        .hover(move |s| s.bg(hover_bg))
                        .on_click(|_, window, cx| {
                            cx.stop_propagation();
                            window.minimize_window();
                        })
                        .child(icon_svg("icons/minus.svg", 13.5, control_ink)),
                )
                .child(
                    div()
                        .id("win-maximize")
                        .size(px(28.0))
                        .rounded(px(8.0))
                        .flex()
                        .items_center()
                        .justify_center()
                        .cursor_pointer()
                        .hover(move |s| s.bg(hover_bg))
                        .on_click(|_, window, cx| {
                            cx.stop_propagation();
                            window.zoom_window();
                        })
                        .child(icon_svg("icons/maximize.svg", 12.5, control_ink)),
                )
                .child(
                    div()
                        .id("win-close")
                        .group("win-close")
                        .size(px(28.0))
                        .rounded(px(8.0))
                        .flex()
                        .items_center()
                        .justify_center()
                        .cursor_pointer()
                        .hover(move |s| s.bg(close_hover))
                        .on_click(cx.listener(|this, _, window, cx| {
                            cx.stop_propagation();
                            this.request_close_window(window, cx);
                        }))
                        .child(
                            icon_svg("icons/close.svg", 13.5, control_ink)
                                .group_hover("win-close", move |s| s.text_color(close_hover_fg)),
                        ),
                ),
        )
}

fn osmose_navigation(
    app: &SonydyApp,
    compact: bool,
    palette: &ThemePalette,
    cx: &mut Context<SonydyApp>,
) -> impl IntoElement {
    let mut nav = div()
        .flex()
        .items_center()
        .gap(px(3.))
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation());
    for (view, label, icon) in [
        (ActiveView::Home, crate::i18n::tr("Morceaux", "Tracks"), "icons/list.svg"),
        (ActiveView::Albums, "Albums", "icons/albums.svg"),
        (ActiveView::Favorites, crate::i18n::tr("Favoris", "Favorites"), "icons/heart.svg"),
        (ActiveView::MostPlayed, crate::i18n::tr("Populaires", "Most played"), "icons/star.svg"),
        (ActiveView::Playlists, "Playlists", "icons/playlist.svg"),
    ] {
        let label = if compact && app.active_view.title() != view.title() {
            ""
        } else {
            label
        };
        let selected = app.active_view.title() == view.title()
            && !app.now_playing_open
            && app.search_query.is_empty();
        let hover = palette.surface_hover;
        nav = nav.child(
            div()
                .id(view.title())
                .cursor_pointer()
                .h(px(36.))
                .px(px(if label.is_empty() { 9. } else { 12. }))
                .flex()
                .items_center()
                .gap(px(7.))
                .rounded_full()
                .text_size(px(12.))
                .font_weight(gpui::FontWeight::BOLD)
                .text_color(if selected {
                    palette.text_primary
                } else {
                    palette.text_secondary
                })
                .when(selected, |d| {
                    d.bg(palette.surface)
                        .border_1()
                        .border_color(palette.border_strong)
                })
                .hover(move |s| s.bg(hover))
                .child(icon_svg(
                    icon,
                    16.,
                    if selected {
                        palette.accent
                    } else {
                        palette.text_secondary
                    },
                ))
                .when(!label.is_empty(), |d| d.child(label))
                .on_click(cx.listener(move |this, _, _, cx| {
                    cx.stop_propagation();
                    this.navigate(view.clone());
                    cx.notify();
                })),
        );
    }
    nav
}

fn theme_switch(
    app: &SonydyApp,
    palette: &ThemePalette,
    cx: &mut Context<SonydyApp>,
) -> impl IntoElement {
    let mut group = div()
        .flex()
        .items_center()
        .gap(px(4.))
        .p(px(6.))
        .rounded_full()
        .bg(palette.surface)
        .border_1()
        .border_color(palette.border_strong);
    for theme in crate::models::ThemeId::OSMOSE {
        let (base, _, accent, _) = ThemePalette::preview_swatch(theme);
        let color = if theme == crate::models::ThemeId::Minuit {
            accent
        } else {
            base
        };
        group = group.child(
            div()
                .id(theme.display_name())
                .size(px(22.))
                .rounded_full()
                .cursor_pointer()
                .flex()
                .items_center()
                .justify_center()
                .when(theme == app.settings.theme, |d| {
                    d.border_1().border_color(palette.text_primary)
                })
                .hover(move |s| s.border_1().border_color(accent))
                .child(
                    div()
                        .size(px(15.))
                        .rounded_full()
                        .border_1()
                        .border_color(palette.text_secondary)
                        .bg(color),
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    cx.stop_propagation();
                    this.set_theme(theme);
                    cx.notify();
                })),
        );
    }
    group
}
