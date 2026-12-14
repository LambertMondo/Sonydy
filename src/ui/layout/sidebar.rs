use crate::app::{ActiveInput, ActiveView, SonydyApp};
use crate::theme::{rgba_u8, ThemePalette};
use crate::ui::components::button::{icon_button, icon_svg};
use crate::ui::layout::LayoutMode;
use gpui::{div, prelude::*, px, Context, IntoElement};

/// Barre de recherche interactive réutilisable (sidebar bureau & en-tête mobile) —
/// bloque la propagation du clic pour ne jamais perdre le focus immédiatement.
pub fn render_search_field(
    app: &SonydyApp,
    palette: &ThemePalette,
    compact_hint: bool,
    cx: &mut Context<SonydyApp>,
) -> impl IntoElement {
    let search_focused = app.active_input == ActiveInput::Search;
    let search_display = if app.search_query.is_empty() && !search_focused {
        "Rechercher un titre, artiste, album…".to_string()
    } else if search_focused {
        format!("{}|", app.search_query)
    } else {
        app.search_query.clone()
    };
    let search_is_placeholder = app.search_query.is_empty() && !search_focused;

    div()
        .id("sonydy-search-field")
        .w_full()
        .h(px(36.0))
        .px(px(10.0))
        .rounded(px(10.0))
        .bg(if search_focused {
            palette.surface_elevated
        } else {
            palette.surface_subtle
        })
        .border_1()
        .border_color(if search_focused {
            palette.accent
        } else {
            palette.border
        })
        .flex()
        .items_center()
        .gap(px(8.0))
        .cursor_text()
        .on_click(cx.listener(|this, _, window, cx| {
            cx.stop_propagation();
            this.focus_handle.focus(window);
            this.active_input = ActiveInput::Search;
            cx.notify();
        }))
        .child(icon_svg(
            "icons/search.svg",
            14.5,
            if search_focused {
                palette.accent
            } else {
                palette.text_muted
            },
        ))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .text_size(px(13.0))
                .text_color(if search_is_placeholder {
                    palette.text_muted
                } else {
                    palette.text_primary
                })
                .child(search_display),
        )
        .when(!app.search_query.is_empty(), |d| {
            d.child(
                icon_button(
                    "search-clear",
                    "icons/close.svg",
                    12.0,
                    22.0,
                    palette.text_muted,
                    palette,
                )
                .on_click(cx.listener(|this, _, _, cx| {
                    cx.stop_propagation();
                    this.search_query.clear();
                    cx.notify();
                })),
            )
        })
        .when(app.search_query.is_empty() && !compact_hint, |d| {
            d.child(
                div()
                    .px(px(5.0))
                    .py(px(1.5))
                    .rounded(px(5.0))
                    .bg(palette.surface_subtle)
                    .border_1()
                    .border_color(palette.border)
                    .text_size(px(10.0))
                    .text_color(palette.text_muted)
                    .child("Ctrl+K"),
            )
        })
}

/// Barre latérale adaptative : complète en Desktop (244px), rail d'icônes fin en Tablet (66px).
pub fn render_sidebar(
    app: &SonydyApp,
    layout: LayoutMode,
    bottom_left_rounding: f32,
    palette: &ThemePalette,
    cx: &mut Context<SonydyApp>,
) -> impl IntoElement {
    let is_rail = layout == LayoutMode::Tablet;
    let scale = app.font_scale();
    let fav_count = app.tracks.iter().filter(|t| t.is_favorite).count();
    let album_count = app.albums.len();

    let nav_item = |id: &'static str,
                    icon: &'static str,
                    label: &'static str,
                    count: Option<usize>,
                    active: bool,
                    target: ActiveView,
                    cx: &mut Context<SonydyApp>| {
        let hover_bg = palette.surface_hover;
        let text_col = if active {
            palette.accent
        } else {
            palette.text_secondary
        };
        let mut btn = div()
            .id(id)
            .w_full()
            .h(px(38.0))
            .px(px(if is_rail { 0.0 } else { 11.0 }))
            .rounded(px(10.0))
            .flex()
            .items_center()
            .when(is_rail, |d| d.justify_center())
            .gap(px(11.0))
            .cursor_pointer()
            .when(active, |d| d.bg(palette.accent_soft))
            .when(!active, |d| d.hover(move |s| s.bg(hover_bg)))
            .on_click(cx.listener(move |this, _, _, cx| {
                cx.stop_propagation();
                this.navigate(target.clone());
                cx.notify();
            }))
            .child(icon_svg(icon, 17.0, text_col));

        if !is_rail {
            btn = btn.child(
                div()
                    .flex_1()
                    .text_size(px(13.8 * scale))
                    .font_weight(if active {
                        gpui::FontWeight::SEMIBOLD
                    } else {
                        gpui::FontWeight::MEDIUM
                    })
                    .text_color(text_col)
                    .child(label),
            );
            if let Some(n) = count {
                btn = btn.child(
                    div()
                        .text_size(px(11.8))
                        .text_color(if active {
                            palette.accent
                        } else {
                            palette.text_muted
                        })
                        .child(format!("{n}")),
                );
            }
        }
        btn
    };

    let mut playlist_items = div().flex().flex_col().gap(px(2.0));
    if !is_rail {
        for pl in &app.playlists {
            let pl_id = pl.id;
            let active = app.active_view == ActiveView::PlaylistDetail(pl_id);
            let hover_bg = palette.surface_hover;
            let text_col = if active {
                palette.accent
            } else {
                palette.text_secondary
            };
            playlist_items = playlist_items.child(
                div()
                    .id(("sidebar-pl", pl_id as usize))
                    .w_full()
                    .h(px(35.0))
                    .px(px(11.0))
                    .rounded(px(10.0))
                    .flex()
                    .items_center()
                    .gap(px(10.0))
                    .cursor_pointer()
                    .when(active, |d| d.bg(palette.accent_soft))
                    .when(!active, |d| d.hover(move |s| s.bg(hover_bg)))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        cx.stop_propagation();
                        this.navigate(ActiveView::PlaylistDetail(pl_id));
                        cx.notify();
                    }))
                    .child(icon_svg("icons/list.svg", 14.5, text_col))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_size(px(13.2 * scale))
                            .font_weight(if active {
                                gpui::FontWeight::SEMIBOLD
                            } else {
                                gpui::FontWeight::MEDIUM
                            })
                            .text_color(text_col)
                            .child(pl.name.clone()),
                    )
                    .child(
                        div()
                            .text_size(px(11.5))
                            .text_color(palette.text_muted)
                            .child(format!("{}", pl.track_ids.len())),
                    ),
            );
        }
    }

    let status_text = if app.is_scanning {
        "Analyse en cours…".to_string()
    } else if app.tracks.is_empty() {
        "Aucun titre · Ajouter".to_string()
    } else {
        format!("{} titres · Tous formats", app.tracks.len())
    };

    div()
        .w(px(if is_rail { 66.0 } else { 244.0 }))
        .h_full()
        .flex_shrink_0()
        .rounded_bl(px(bottom_left_rounding))
        .bg(palette.sidebar_bg)
        .border_r_1()
        .border_color(palette.border)
        .px(px(if is_rail { 10.0 } else { 14.0 }))
        .py(px(14.0))
        .flex()
        .flex_col()
        .gap(px(14.0))
        .when(!is_rail, |d| d.child(render_search_field(app, palette, false, cx)))
        .when(is_rail, |d| {
            d.child(
                icon_button(
                    "rail-search-btn",
                    "icons/search.svg",
                    16.5,
                    42.0,
                    if app.active_input == ActiveInput::Search {
                        palette.accent
                    } else {
                        palette.text_secondary
                    },
                    palette,
                )
                .on_click(cx.listener(|this, _, window, cx| {
                    cx.stop_propagation();
                    this.focus_handle.focus(window);
                    this.active_input = ActiveInput::Search;
                    cx.notify();
                })),
            )
        })
        .child(
            div()
                .id("sidebar-scroll")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .flex()
                .flex_col()
                .gap(px(18.0))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(3.0))
                        .when(!is_rail, |d| {
                            d.child(
                                div()
                                    .px(px(10.0))
                                    .mb(px(3.0))
                                    .text_size(px(10.5))
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_color(palette.text_muted)
                                    .child("BIBLIOTHÈQUE"),
                            )
                        })
                        .child(nav_item(
                            "nav-home",
                            "icons/chart.svg",
                            "Plus écoutés",
                            None,
                            app.search_query.is_empty() && app.active_view == ActiveView::Home,
                            ActiveView::Home,
                            cx,
                        ))
                        .child(nav_item(
                            "nav-albums",
                            "icons/albums.svg",
                            "Albums",
                            Some(album_count),
                            app.search_query.is_empty()
                                && matches!(
                                    app.active_view,
                                    ActiveView::Albums | ActiveView::AlbumDetail(_)
                                ),
                            ActiveView::Albums,
                            cx,
                        ))
                        .child(nav_item(
                            "nav-favorites",
                            "icons/heart.svg",
                            "Favoris",
                            Some(fav_count),
                            app.search_query.is_empty() && app.active_view == ActiveView::Favorites,
                            ActiveView::Favorites,
                            cx,
                        ))
                        .child(nav_item(
                            "nav-playlists",
                            "icons/playlist.svg",
                            "Playlists",
                            Some(app.playlists.len()),
                            app.search_query.is_empty() && app.active_view == ActiveView::Playlists,
                            ActiveView::Playlists,
                            cx,
                        )),
                )
                .when(!is_rail, |d| {
                    d.child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(4.0))
                            .child(
                                div()
                                    .px(px(10.0))
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .child(
                                        div()
                                            .text_size(px(10.5))
                                            .font_weight(gpui::FontWeight::SEMIBOLD)
                                            .text_color(palette.text_muted)
                                            .child("VOS PLAYLISTS"),
                                    )
                                    .child(
                                        icon_button(
                                            "sidebar-add-playlist",
                                            "icons/plus.svg",
                                            13.5,
                                            24.0,
                                            palette.text_muted,
                                            palette,
                                        )
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            cx.stop_propagation();
                                            this.open_create_playlist_modal();
                                            cx.notify();
                                        })),
                                    ),
                            )
                            .child(playlist_items),
                    )
                }),
        )
        .child(
            div()
                .pt(px(10.0))
                .border_t_1()
                .border_color(palette.border)
                .flex()
                .flex_col()
                .gap(px(8.0))
                .child(nav_item(
                    "nav-settings",
                    "icons/settings.svg",
                    "Paramètres",
                    None,
                    app.search_query.is_empty() && app.active_view == ActiveView::Settings,
                    ActiveView::Settings,
                    cx,
                ))
                .when(!is_rail, |d| {
                    d.child(
                        div()
                            .id("sidebar-status-pill")
                            .px(px(10.0))
                            .py(px(7.0))
                            .rounded(px(10.0))
                            .bg(palette.surface_subtle)
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .cursor_pointer()
                            .on_click(cx.listener(|this, _, _, cx| {
                                cx.stop_propagation();
                                if this.tracks.is_empty() {
                                    this.pick_and_add_folder();
                                } else {
                                    this.trigger_rescan(true);
                                }
                                cx.notify();
                            }))
                            .child(
                                div()
                                    .size(px(7.0))
                                    .rounded(px(999.0))
                                    .bg(if app.is_scanning {
                                        palette.accent
                                    } else {
                                        rgba_u8(92, 168, 120, 1.0)
                                    }),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .truncate()
                                    .text_size(px(11.8))
                                    .text_color(palette.text_muted)
                                    .child(status_text),
                            ),
                    )
                }),
        )
}

/// Barre de navigation basse compacte pour la disposition mobile / légère (< 600px).
pub fn render_mobile_bottom_nav(
    app: &SonydyApp,
    bottom_rounding: f32,
    palette: &ThemePalette,
    cx: &mut Context<SonydyApp>,
) -> impl IntoElement {
    let tab = |id: &'static str,
               icon: &'static str,
               label: &'static str,
               active: bool,
               target: ActiveView,
               cx: &mut Context<SonydyApp>| {
        let col = if active {
            palette.accent
        } else {
            palette.text_muted
        };
        div()
            .id(id)
            .flex_1()
            .py(px(6.0))
            .rounded(px(10.0))
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(3.0))
            .cursor_pointer()
            .when(active, |d| d.bg(palette.accent_soft))
            .on_click(cx.listener(move |this, _, _, cx| {
                cx.stop_propagation();
                this.navigate(target.clone());
                cx.notify();
            }))
            .child(icon_svg(icon, 18.0, col))
            .child(
                div()
                    .text_size(px(10.0))
                    .font_weight(if active {
                        gpui::FontWeight::SEMIBOLD
                    } else {
                        gpui::FontWeight::NORMAL
                    })
                    .text_color(col)
                    .child(label),
            )
    };

    div()
        .w_full()
        .px(px(8.0))
        .py(px(6.0))
        .rounded_b(px(bottom_rounding))
        .bg(palette.sidebar_bg)
        .border_t_1()
        .border_color(palette.border)
        .flex()
        .items_center()
        .gap(px(4.0))
        .child(tab(
            "mob-home",
            "icons/chart.svg",
            "Écoutes",
            app.search_query.is_empty() && app.active_view == ActiveView::Home,
            ActiveView::Home,
            cx,
        ))
        .child(tab(
            "mob-albums",
            "icons/albums.svg",
            "Albums",
            app.search_query.is_empty()
                && matches!(
                    app.active_view,
                    ActiveView::Albums | ActiveView::AlbumDetail(_)
                ),
            ActiveView::Albums,
            cx,
        ))
        .child(tab(
            "mob-favs",
            "icons/heart.svg",
            "Favoris",
            app.search_query.is_empty() && app.active_view == ActiveView::Favorites,
            ActiveView::Favorites,
            cx,
        ))
        .child(tab(
            "mob-pl",
            "icons/playlist.svg",
            "Playlists",
            app.search_query.is_empty()
                && matches!(
                    app.active_view,
                    ActiveView::Playlists | ActiveView::PlaylistDetail(_)
                ),
            ActiveView::Playlists,
            cx,
        ))
        .child(tab(
            "mob-settings",
            "icons/settings.svg",
            "Réglages",
            app.search_query.is_empty() && app.active_view == ActiveView::Settings,
            ActiveView::Settings,
            cx,
        ))
}
