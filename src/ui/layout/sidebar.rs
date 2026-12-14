use crate::app::{ActiveInput, ActiveView, SonydyApp};
use crate::theme::{PageFamily, Radii, ThemePalette};
use crate::ui::components::artwork::ambient_nav_chrome_layer;
use crate::ui::components::button::{icon_button, icon_svg};
use crate::ui::components::glass_panel::glass_elevated;
use crate::ui::layout::LayoutMode;
use gpui::{
    div, ease_out_quint, prelude::*, px, Animation, AnimationExt, Context, IntoElement,
};
use std::time::Duration;

/// Barre de recherche interactive réutilisable (rail bureau & barre flottante mobile).
pub fn render_search_field(
    app: &SonydyApp,
    palette: &ThemePalette,
    pill_style: bool,
    cx: &mut Context<SonydyApp>,
) -> impl IntoElement {
    let search_focused = app.active_input == ActiveInput::Search;
    let search_display = if app.search_query.is_empty() && !search_focused {
        "Rechercher…".to_string()
    } else if search_focused {
        format!("{}|", app.search_query)
    } else {
        app.search_query.clone()
    };
    let search_is_placeholder = app.search_query.is_empty() && !search_focused;

    div()
        .id("sonydy-search-field")
        .w_full()
        .h(px(if pill_style { 44.0 } else { 36.0 }))
        .px(px(if pill_style { 14.0 } else { 10.0 }))
        .rounded(px(if pill_style {
            Radii::PILL
        } else {
            Radii::CARD
        }))
        .bg(if search_focused {
            palette.surface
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
            15.0,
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
        .when(!app.search_query.is_empty() || pill_style, |d| {
            d.child(
                icon_button(
                    "search-clear",
                    "icons/close.svg",
                    12.5,
                    24.0,
                    palette.text_muted,
                    palette,
                )
                .on_click(cx.listener(|this, _, _, cx| {
                    cx.stop_propagation();
                    this.search_query.clear();
                    this.active_input = ActiveInput::None;
                    this.mobile_search_open = false;
                    cx.notify();
                })),
            )
        })
        .when(app.search_query.is_empty() && !pill_style, |d| {
            d.child(
                div()
                    .px(px(5.0))
                    .py(px(1.5))
                    .rounded(px(Radii::CONTROL))
                    .bg(palette.surface)
                    .border_1()
                    .border_color(palette.border)
                    .text_size(px(10.0))
                    .text_color(palette.text_muted)
                    .child("Ctrl+K"),
            )
        })
}

/// Rail de navigation latéral repliable manuellement (« The Clean Aperture ») :
/// liste unique sans titres de section, familles chromatiques douces, pied épinglé compact.
pub fn render_sidebar(
    app: &SonydyApp,
    layout: LayoutMode,
    bottom_left_rounding: f32,
    palette: &ThemePalette,
    cx: &mut Context<SonydyApp>,
) -> impl IntoElement {
    // Sur Tablette, en repli manuel OU lorsque le lecteur agrandi est ouvert dans le shell,
    // le rail latéral s'affiche en mode icônes compact (68 px) toujours accessible.
    let is_rail = layout == LayoutMode::Tablet || app.sidebar_collapsed || app.now_playing_open;
    let scale = app.font_scale();
    let fav_count = app.tracks.iter().filter(|t| t.is_favorite).count();
    let popular_count = app.most_played_ids.len();
    let album_count = app.albums.len();

    let nav_item = |id: &'static str,
                    icon: &'static str,
                    label: &'static str,
                    count: Option<usize>,
                    family: PageFamily,
                    active: bool,
                    target: ActiveView,
                    cx: &mut Context<SonydyApp>| {
        let hover_bg = palette.surface_hover;
        let (fam_fg, fam_bg) = palette.family_colors(family);
        let text_col = if active { fam_fg } else { palette.text_secondary };

        let mut btn = div()
            .id(id)
            .relative()
            .w_full()
            .h(px(40.0))
            .px(px(if is_rail { 0.0 } else { 11.0 }))
            .rounded(px(Radii::CONTROL))
            .flex()
            .items_center()
            .when(is_rail, |d| d.justify_center())
            .gap(px(11.0))
            .cursor_pointer()
            .when(active, |d| d.bg(fam_bg))
            .when(!active, |d| d.hover(move |s| s.bg(hover_bg)))
            .on_click(cx.listener(move |this, _, _, cx| {
                cx.stop_propagation();
                this.navigate(target.clone());
                cx.notify();
            }))
            .when(active, |d| {
                d.child(
                    div()
                        .absolute()
                        .left(px(0.0))
                        .top(px(10.0))
                        .w(px(3.0))
                        .h(px(20.0))
                        .rounded(px(999.0))
                        .bg(fam_fg),
                )
            })
            .child(icon_svg(icon, 18.0, text_col));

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
                        .font_weight(if active {
                            gpui::FontWeight::SEMIBOLD
                        } else {
                            gpui::FontWeight::NORMAL
                        })
                        .text_color(if active { fam_fg } else { palette.text_muted })
                        .child(format!("{n}")),
                );
            }
        }
        btn
    };

    let (pl_fg, pl_bg) = palette.family_colors(PageFamily::Playlists);
    let mut playlist_items = div().flex().flex_col().gap(px(2.0));
    if !is_rail && !app.playlists.is_empty() {
        for pl in &app.playlists {
            let pl_id = pl.id;
            let active = app.active_view == ActiveView::PlaylistDetail(pl_id);
            let hover_bg = palette.surface_hover;
            let text_col = if active {
                pl_fg
            } else {
                palette.text_secondary
            };
            playlist_items = playlist_items.child(
                div()
                    .id(("sidebar-pl", pl_id as usize))
                    .w_full()
                    .h(px(36.0))
                    .px(px(11.0))
                    .rounded(px(Radii::CONTROL))
                    .flex()
                    .items_center()
                    .gap(px(10.0))
                    .cursor_pointer()
                    .when(active, |d| d.bg(pl_bg))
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

    let footer_summary = app.library_formats_summary();
    let on_settings = !app.now_playing_open
        && app.search_query.is_empty()
        && app.active_view == ActiveView::Settings;
    let can_toggle_rail = layout == LayoutMode::Desktop;
    let target_w = if is_rail { 68.0 } else { 240.0 };
    let from_w = if app.sidebar_anim_epoch == 0 || layout == LayoutMode::Tablet {
        target_w
    } else if is_rail {
        240.0
    } else {
        68.0
    };
    let hover_bg = palette.surface_hover;
    let settings_fg = if on_settings {
        palette.accent
    } else {
        palette.text_secondary
    };

    div()
        .w(px(target_w))
        .h_full()
        .flex_shrink_0()
        .overflow_hidden()
        .rounded_bl(px(bottom_left_rounding))
        .px(px(if is_rail { 10.0 } else { 12.0 }))
        .pt(px(8.0))
        .pb(px(4.0))
        .flex()
        .flex_col()
        .gap(px(12.0))
        // Haut du rail : recherche + bouton repli/dépli manuel
        .when(!is_rail, |d| {
            d.child(
                div()
                    .w_full()
                    .flex()
                    .items_center()
                    .gap(px(6.0))
                    .child(div().flex_1().min_w_0().child(render_search_field(
                        app, palette, false, cx,
                    )))
                    .when(can_toggle_rail, |d| {
                        d.child(
                            icon_button(
                                "rail-collapse-btn",
                                "icons/panel-left.svg",
                                16.0,
                                32.0,
                                palette.text_muted,
                                palette,
                            )
                            .on_click(cx.listener(|this, _, _, cx| {
                                cx.stop_propagation();
                                this.toggle_sidebar_collapsed();
                                cx.notify();
                            })),
                        )
                    }),
            )
        })
        .when(is_rail, |d| {
            d.child(
                div()
                    .w_full()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(6.0))
                    .when(can_toggle_rail, |d| {
                        d.child(
                            icon_button(
                                "rail-expand-btn",
                                "icons/panel-left.svg",
                                17.0,
                                38.0,
                                palette.text_secondary,
                                palette,
                            )
                            .on_click(cx.listener(|this, _, _, cx| {
                                cx.stop_propagation();
                                this.toggle_sidebar_collapsed();
                                cx.notify();
                            })),
                        )
                    })
                    .child(
                        icon_button(
                            "rail-search-btn",
                            "icons/search.svg",
                            16.5,
                            38.0,
                            if app.active_input == ActiveInput::Search {
                                palette.accent
                            } else {
                                palette.text_secondary
                            },
                            palette,
                        )
                        .on_click(cx.listener(|this, _, window, cx| {
                            cx.stop_propagation();
                            this.open_search(window);
                            cx.notify();
                        })),
                    ),
            )
        })
        // Liste unique sans sur-titres de section (façon rail CamerInd)
        .child(
            div()
                .id("sidebar-scroll")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .flex()
                .flex_col()
                .gap(px(12.0))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(3.0))
                        .child(nav_item(
                            "nav-home",
                            "icons/music-note.svg",
                            "Accueil",
                            Some(app.tracks.len()),
                            PageFamily::Home,
                            !app.now_playing_open
                                && app.search_query.is_empty()
                                && app.active_view == ActiveView::Home,
                            ActiveView::Home,
                            cx,
                        ))
                        .child(nav_item(
                            "nav-popular",
                            "icons/star.svg",
                            "Populaires",
                            Some(popular_count),
                            PageFamily::MostPlayed,
                            !app.now_playing_open
                                && app.search_query.is_empty()
                                && app.active_view == ActiveView::MostPlayed,
                            ActiveView::MostPlayed,
                            cx,
                        ))
                        .child(nav_item(
                            "nav-albums",
                            "icons/albums.svg",
                            "Albums",
                            Some(album_count),
                            PageFamily::Albums,
                            !app.now_playing_open
                                && app.search_query.is_empty()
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
                            PageFamily::Favorites,
                            !app.now_playing_open
                                && app.search_query.is_empty()
                                && app.active_view == ActiveView::Favorites,
                            ActiveView::Favorites,
                            cx,
                        ))
                        .child(nav_item(
                            "nav-playlists",
                            "icons/playlist.svg",
                            "Playlists",
                            Some(app.playlists.len()),
                            PageFamily::Playlists,
                            !app.now_playing_open
                                && app.search_query.is_empty()
                                && app.active_view == ActiveView::Playlists,
                            ActiveView::Playlists,
                            cx,
                        )),
                )
                .when(!is_rail, |d| {
                    d.child(
                        div()
                            .pt(px(10.0))
                            .border_t_1()
                            .border_color(palette.border)
                            .flex()
                            .flex_col()
                            .gap(px(4.0))
                            .child(
                                div()
                                    .w_full()
                                    .px(px(10.0))
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .child(
                                        div()
                                            .text_size(px(10.8))
                                            .font_weight(gpui::FontWeight::BOLD)
                                            .text_color(palette.text_muted)
                                            .child("MES PLAYLISTS"),
                                    )
                                    .child(
                                        icon_button(
                                            "sidebar-add-playlist",
                                            "icons/plus.svg",
                                            13.5,
                                            26.0,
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
                            .when(!app.playlists.is_empty(), |d| d.child(playlist_items)),
                    )
                }),
        )
        // Pied épuré façon Clean Aperture : entrée pleine largeur « Paramètres » + résumé titres & formats
        .child(
            div()
                .pt(px(10.0))
                .border_t_1()
                .border_color(palette.border)
                .flex()
                .flex_col()
                .when(is_rail, |d| d.items_center().gap(px(4.0)))
                .when(!is_rail, |d| d.gap(px(4.0)))
                .child(
                    div()
                        .id("nav-settings")
                        .relative()
                        .w_full()
                        .h(px(40.0))
                        .px(px(if is_rail { 0.0 } else { 11.0 }))
                        .rounded(px(Radii::CONTROL))
                        .flex()
                        .items_center()
                        .when(is_rail, |d| d.justify_center())
                        .gap(px(11.0))
                        .cursor_pointer()
                        .when(on_settings, |d| d.bg(palette.accent_soft))
                        .when(!on_settings, |d| d.hover(move |s| s.bg(hover_bg)))
                        .on_click(cx.listener(|this, _, _, cx| {
                            cx.stop_propagation();
                            this.navigate(ActiveView::Settings);
                            cx.notify();
                        }))
                        .when(on_settings, |d| {
                            d.child(
                                div()
                                    .absolute()
                                    .left(px(0.0))
                                    .top(px(10.0))
                                    .w(px(3.0))
                                    .h(px(20.0))
                                    .rounded(px(999.0))
                                    .bg(palette.accent),
                            )
                        })
                        .child(icon_svg("icons/settings.svg", 17.5, settings_fg))
                        .when(!is_rail, |d| {
                            d.child(
                                div()
                                    .flex_1()
                                    .text_size(px(13.8 * scale))
                                    .font_weight(if on_settings {
                                        gpui::FontWeight::SEMIBOLD
                                    } else {
                                        gpui::FontWeight::MEDIUM
                                    })
                                    .text_color(settings_fg)
                                    .child("Paramètres"),
                            )
                        }),
                )
                .when(!is_rail, |d| {
                    let dot_col = if app.is_scanning {
                        palette.accent
                    } else if palette.is_dark {
                        crate::theme::rgba_u8(110, 210, 155, 0.85)
                    } else {
                        crate::theme::rgba_u8(28, 138, 86, 0.85)
                    };
                    let pill_border_hover = palette.border_hover;
                    d.child(
                        div()
                            .id("sidebar-status-meta")
                            .group("sb-lib-pill")
                            .w_full()
                            .px(px(10.0))
                            .py(px(6.0))
                            .rounded(px(Radii::CONTROL))
                            .bg(palette.surface_subtle.opacity(0.65))
                            .border_1()
                            .border_color(palette.border)
                            .flex()
                            .items_center()
                            .gap(px(7.0))
                            .cursor_pointer()
                            .hover(move |s| s.bg(hover_bg).border_color(pill_border_hover))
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
                                    .size(px(6.0))
                                    .flex_shrink_0()
                                    .rounded(px(Radii::PILL))
                                    .bg(dot_col),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .truncate()
                                    .text_size(px(11.2))
                                    .font_weight(gpui::FontWeight::MEDIUM)
                                    .text_color(palette.text_muted)
                                    .child(footer_summary),
                            )
                            .child(
                                icon_svg("icons/refresh.svg", 12.5, palette.text_muted)
                                    .opacity(0.45)
                                    .group_hover("sb-lib-pill", |s| s.opacity(1.0)),
                            ),
                    )
                }),
        )
        .with_animation(
            ("sidebar-shrink", app.sidebar_anim_epoch),
            Animation::new(Duration::from_millis(220)).with_easing(ease_out_quint()),
            move |el, t| el.w(px(from_w + (target_w - from_w) * t)),
        )
}

/// Barre basse mobile flottante en capsule + rond loupe séparé (« AppGlass » CamerInd / Apple Music) :
/// détachée de 10 px des bords, 60 px de haut en capsule + rond de 52 px qui s'étire en recherche au clic.
pub fn render_mobile_bottom_nav(
    app: &SonydyApp,
    palette: &ThemePalette,
    cx: &mut Context<SonydyApp>,
) -> impl IntoElement {
    let search_expanded = app.mobile_search_open || !app.search_query.is_empty();

    if search_expanded {
        return div()
            .w_full()
            .px(px(10.0))
            .pb(px(10.0))
            .child(
                div()
                    .w_full()
                    .child(
                        glass_elevated(palette)
                            .relative()
                            .block_mouse_except_scroll()
                            .rounded(px(26.0))
                            .p(px(5.0))
                            .when_some(
                                ambient_nav_chrome_layer(
                                    app.blurred_backdrop.as_ref(),
                                    25.0,
                                    app.settings.ambient_glow,
                                    palette,
                                ),
                                |d, bg| d.child(bg),
                            )
                            .child(render_search_field(app, palette, true, cx)),
                    )
                    .with_animation(
                        ("mob-search-pill-open", app.search_anim_epoch),
                        Animation::new(Duration::from_millis(240)).with_easing(ease_out_quint()),
                        |el, t| el.opacity(0.20 + 0.80 * t).pl(px((1.0 - t) * 160.0)),
                    ),
            )
            .into_any_element();
    }

    let tab = |id: &'static str,
               icon: &'static str,
               label: &'static str,
               family: PageFamily,
               active: bool,
               target: ActiveView,
               cx: &mut Context<SonydyApp>| {
        let (fam_fg, fam_bg) = palette.family_colors(family);
        let col = if active { fam_fg } else { palette.text_muted };
        div()
            .id(id)
            .flex_1()
            .h(px(50.0))
            .rounded(px(25.0))
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(2.5))
            .cursor_pointer()
            .when(active, |d| d.bg(fam_bg))
            .on_click(cx.listener(move |this, _, _, cx| {
                cx.stop_propagation();
                this.navigate(target.clone());
                cx.notify();
            }))
            .child(icon_svg(icon, 19.0, col))
            .child(
                div()
                    .text_size(px(10.2))
                    .font_weight(if active {
                        gpui::FontWeight::BOLD
                    } else {
                        gpui::FontWeight::MEDIUM
                    })
                    .text_color(col)
                    .child(label),
            )
    };

    div()
        .w_full()
        .px(px(10.0))
        .pb(px(10.0))
        .flex()
        .items_center()
        .gap(px(8.0))
        // Pilule flottante des 4 destinations musicales (60 px de haut, même teinte floutée que le lecteur)
        .child(
            glass_elevated(palette)
                .relative()
                .block_mouse_except_scroll()
                .flex_1()
                .h(px(60.0))
                .px(px(5.0))
                .rounded(px(30.0))
                .flex()
                .items_center()
                .gap(px(2.0))
                .when_some(
                    ambient_nav_chrome_layer(
                        app.blurred_backdrop.as_ref(),
                        29.0,
                        app.settings.ambient_glow,
                        palette,
                    ),
                    |d, bg| d.child(bg),
                )
                .child(tab(
                    "mob-home",
                    "icons/music-note.svg",
                    "Accueil",
                    PageFamily::Home,
                    app.search_query.is_empty() && app.active_view == ActiveView::Home,
                    ActiveView::Home,
                    cx,
                ))
                .child(tab(
                    "mob-albums",
                    "icons/albums.svg",
                    "Albums",
                    PageFamily::Albums,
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
                    PageFamily::Favorites,
                    app.search_query.is_empty() && app.active_view == ActiveView::Favorites,
                    ActiveView::Favorites,
                    cx,
                ))
                .child(tab(
                    "mob-pl",
                    "icons/playlist.svg",
                    "Playlists",
                    PageFamily::Playlists,
                    app.search_query.is_empty()
                        && matches!(
                            app.active_view,
                            ActiveView::Playlists | ActiveView::PlaylistDetail(_)
                        ),
                    ActiveView::Playlists,
                    cx,
                )),
        )
        // Rond de loupe séparé (52×52 px) centré sur la pilule — même teinte floutée que le lecteur
        .child(
            glass_elevated(palette)
                .id("mob-search-orb")
                .relative()
                .block_mouse_except_scroll()
                .size(px(52.0))
                .rounded(px(26.0))
                .flex_shrink_0()
                .flex()
                .items_center()
                .justify_center()
                .when_some(
                    ambient_nav_chrome_layer(
                        app.blurred_backdrop.as_ref(),
                        25.0,
                        app.settings.ambient_glow,
                        palette,
                    ),
                    |d, bg| d.child(bg),
                )
                .cursor_pointer()
                .on_click(cx.listener(|this, _, window, cx| {
                    cx.stop_propagation();
                    this.open_search(window);
                    cx.notify();
                }))
                .child(icon_svg("icons/search.svg", 20.0, palette.text_primary)),
        )
        .into_any_element()
}
