use crate::app::{ActiveInput, ActiveView, SonydyApp};
use crate::theme::{rgba_u8, ThemePalette};
use crate::ui::components::button::{icon_button, icon_svg};
use gpui::{div, linear_color_stop, linear_gradient, prelude::*, px, Context, IntoElement};

pub fn render_sidebar(
    app: &SonydyApp,
    palette: &ThemePalette,
    cx: &mut Context<SonydyApp>,
) -> impl IntoElement {
    let scale = app.font_scale();
    let search_focused = app.active_input == ActiveInput::Search;
    let search_display = if app.search_query.is_empty() && !search_focused {
        "Rechercher…".to_string()
    } else if search_focused {
        format!("{}|", app.search_query)
    } else {
        app.search_query.clone()
    };
    let search_is_placeholder = app.search_query.is_empty() && !search_focused;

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
            .px(px(11.0))
            .rounded(px(10.0))
            .flex()
            .items_center()
            .gap(px(11.0))
            .cursor_pointer()
            .when(active, |d| d.bg(palette.accent_soft))
            .when(!active, |d| d.hover(move |s| s.bg(hover_bg)))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.navigate(target.clone());
                cx.notify();
            }))
            .child(icon_svg(icon, 16.5, text_col))
            .child(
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
        btn
    };

    let mut playlist_items = div().flex().flex_col().gap(px(2.0));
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

    let status_text = if app.is_scanning {
        "Analyse en cours…".to_string()
    } else if app.tracks.is_empty() {
        "Aucun titre · Ajouter un dossier".to_string()
    } else {
        format!("{} titres · Tous formats", app.tracks.len())
    };

    div()
        .w(px(248.0))
        .h_full()
        .flex_shrink_0()
        .bg(palette.sidebar_bg)
        .border_r_1()
        .border_color(palette.border)
        .px(px(14.0))
        .py(px(16.0))
        .flex()
        .flex_col()
        .gap(px(16.0))
        // En-tête de marque Sonydy
        .child(
            div()
                .px(px(4.0))
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(10.0))
                        .child(
                            div()
                                .size(px(28.0))
                                .rounded(px(9.0))
                                .bg(linear_gradient(
                                    135.0,
                                    linear_color_stop(palette.accent, 0.0),
                                    linear_color_stop(palette.text_primary.opacity(0.85), 1.0),
                                ))
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(icon_svg("icons/logo.svg", 16.0, palette.accent_contrast)),
                        )
                        .child(
                            div()
                                .text_size(px(17.0))
                                .font_weight(gpui::FontWeight::BOLD)
                                .text_color(palette.text_primary)
                                .child("sonydy"),
                        ),
                ),
        )
        // Barre de recherche instantanée
        .child(
            div()
                .id("sidebar-search")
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
                    this.focus_handle.focus(window);
                    this.active_input = ActiveInput::Search;
                    cx.notify();
                }))
                .child(icon_svg("icons/search.svg", 14.5, palette.text_muted))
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
                .when(app.search_query.is_empty(), |d| {
                    d.child(
                        div()
                            .px(px(5.0))
                            .py(px(1.5))
                            .rounded(px(5.0))
                            .bg(palette.surface_subtle)
                            .border_1()
                            .border_color(palette.border)
                            .text_size(px(10.5))
                            .text_color(palette.text_muted)
                            .child("Ctrl+K"),
                    )
                }),
        )
        // Navigation principale + Playlists (zone scrollable)
        .child(
            div()
                .id("sidebar-scroll")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .flex()
                .flex_col()
                .gap(px(20.0))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(3.0))
                        .child(
                            div()
                                .px(px(10.0))
                                .mb(px(3.0))
                                .text_size(px(10.5))
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .text_color(palette.text_muted)
                                .child("BIBLIOTHÈQUE"),
                        )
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
                .child(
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
                                        this.open_create_playlist_modal();
                                        cx.notify();
                                    })),
                                ),
                        )
                        .child(playlist_items),
                ),
        )
        // Pied de barre latérale : Paramètres & statut bibliothèque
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
                .child(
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
                ),
        )
}
