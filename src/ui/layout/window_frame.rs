use crate::app::{ActiveView, SonydyApp};
use crate::theme::{rgba_u8, Radii, ThemePalette};
use crate::ui::components::button::{icon_svg, sonydy_brand_mark};
use gpui::{
    canvas, div, point, prelude::*, px, transparent_black, Bounds, BoxShadow, Context, CursorStyle,
    Decorations, HitboxBehavior, IntoElement, MouseButton, Pixels, Point, ResizeEdge, Size, Window,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LayoutMode {
    /// Très grand écran (>= 1340 px) : lecteur en coin gauche + file d'attente dessous
    Wide,
    /// Fenêtre bureau classique (880..1340 px)
    Desktop,
    /// Fenêtre intermédiaire / tablette (600..880 px)
    Tablet,
    /// Fenêtre compacte / disposition mobile légère (< 600 px)
    Mobile,
}

impl LayoutMode {
    pub fn from_width(width: Pixels) -> Self {
        let w = f32::from(width);
        if w < 600.0 {
            LayoutMode::Mobile
        } else if w < 880.0 {
            LayoutMode::Tablet
        } else if w < 1340.0 {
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

/// Cadre CSD arrondi, ombré et redimensionnable sur les 8 bords/coins (façon Sidetty + GPUI CSD).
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
                                    Bounds::new(
                                        point(px(0.0), px(0.0)),
                                        window.viewport_size(),
                                    ),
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
                    .on_mouse_down(MouseButton::Left, move |ev, window, _cx| {
                        let sz = window.viewport_size();
                        if let Some(edge) = resize_edge(ev.position, shadow_size, sz) {
                            window.start_window_resize(edge);
                        }
                    })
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

/// Barre de fenêtre personnalisée draggable (clic = déplacer, double-clic = maximiser,
/// clic droit = menu bureau, bascule compacte mobile/bureau + boutons fenêtre).
pub fn render_titlebar(
    app: &SonydyApp,
    layout: LayoutMode,
    top_rounding: f32,
    palette: &ThemePalette,
    cx: &mut Context<SonydyApp>,
) -> impl IntoElement {
    let hover_bg = palette.surface_hover;
    let close_hover = rgba_u8(215, 72, 68, 0.88);
    let close_hover_fg = rgba_u8(255, 250, 248, 1.0);

    let title_label = app.titlebar_breadcrumb();
    let text_primary = palette.text_primary;

    let titlebar_bg = if app.now_playing_open && layout == LayoutMode::Mobile {
        // Sur Mobile sans rail gauche, la barre haute fusionne dans le flou velouté du lecteur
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
        .h(px(40.0))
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
        // Zone draggable : clic gauche déplace (double-clic maximise), clic droit menu bureau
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
        // Gauche : Logo officiel + nom Sonydy
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .child(sonydy_brand_mark(22.0, palette))
                .child(
                    div()
                        .text_size(px(13.5))
                        .font_weight(gpui::FontWeight::BOLD)
                        .text_color(palette.text_primary)
                        .child("sonydy"),
                )
                .when(layout != LayoutMode::Mobile, |d| {
                    d.child(
                        div()
                            .text_size(px(12.0))
                            .text_color(palette.text_muted)
                            .child(format!("·  {title_label}")),
                    )
                }),
        )
        // Espace central libre draggable
        .child(div().flex_1().h_full())
        // Droite : Paramètres (Mobile) + Bascule mode compact/bureau + Réduire / Maximiser / Fermer
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(4.0))
                .on_mouse_down(MouseButton::Left, |_, _, cx| {
                    cx.stop_propagation();
                })
                .when(layout != LayoutMode::Mobile, |d| {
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
                                    palette.text_secondary
                                },
                            )),
                    )
                })
                .when(layout == LayoutMode::Mobile, |d| {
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
                                    palette.text_secondary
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
                                    palette.text_secondary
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
                                    .text_color(palette.text_secondary)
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
                        .child(icon_svg("icons/minus.svg", 13.5, palette.text_secondary)),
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
                        .child(icon_svg("icons/maximize.svg", 12.5, palette.text_secondary)),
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
                            icon_svg("icons/close.svg", 13.5, palette.text_secondary)
                                .group_hover("win-close", move |s| s.text_color(close_hover_fg)),
                        ),
                ),
        )
}
