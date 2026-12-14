use crate::app::{ActiveInput, ActiveView, SonydyApp};
use crate::assets::BRAND_FONT_FAMILY;
use crate::theme::Radii;
use crate::ui::components::artwork::blurred_backdrop_layer;
use crate::ui::components::glass_panel::glass_elevated;
use crate::ui::components::modal::render_modals;
use crate::ui::layout::player_bar::render_player_bar;
use crate::ui::layout::sidebar::{
    render_mobile_bottom_nav, render_search_field, render_sidebar,
};
use crate::ui::layout::window_frame::{
    effective_window_rounding, inner_window_rounding, render_titlebar, wrap_in_window_frame,
    LayoutMode,
};
use crate::ui::views;
use crate::ui::views::home::VIRTUALIZE_THRESHOLD;
use gpui::{
    div, ease_out_quint, prelude::*, px, transparent_black, Animation, AnimationExt, Context,
    IntoElement, Window,
};
use std::time::Duration;

pub fn render_shell(
    app: &SonydyApp,
    window: &mut Window,
    cx: &mut Context<SonydyApp>,
) -> impl IntoElement {
    let palette = app.palette();
    let vp = window.viewport_size();
    let viewport_w = f32::from(vp.width);
    let viewport_h = f32::from(vp.height);
    let layout = LayoutMode::from_width(vp.width);
    let eff_rounding = effective_window_rounding(window);
    let inner_r = inner_window_rounding(window);
    let csd_inset = if eff_rounding > 0.0 { 28.0 } else { 0.0 };
    let modal_layer = render_modals(app, layout, inner_r, &palette, cx);
    let toast_data = app
        .toast
        .as_ref()
        .map(|(m, _, undo)| (m.clone(), undo.is_some()));

    let is_mobile = layout == LayoutMode::Mobile;

    let content_body = if app.now_playing_open && is_mobile {
        // Sur Mobile (< 600 px), pas de rail gauche : lecteur immersif plein cadre sous la barre haute
        let stage_w = (viewport_w - csd_inset).max(320.0);
        let stage_h = (viewport_h - csd_inset - 40.0).max(360.0);
        views::now_playing::render_now_playing_view(
            app, layout, stage_w, stage_h, inner_r, &palette, cx,
        )
        .into_any_element()
    } else {
        let is_collapsed_rail = layout == LayoutMode::Tablet
            || (layout == LayoutMode::Desktop && (app.sidebar_collapsed || app.now_playing_open));
        let pad_x = match layout {
            LayoutMode::Desktop => 28.0,
            LayoutMode::Tablet => 20.0,
            LayoutMode::Mobile => 16.0,
        };
        let sidebar_w = if is_mobile {
            0.0
        } else if is_collapsed_rail {
            68.0
        } else {
            240.0
        };
        let frame_right_inset = if is_mobile { 0.0 } else { 10.0 };
        let pane_width_px = (viewport_w - csd_inset - sidebar_w - frame_right_inset).max(320.0);
        let content_width_px = (pane_width_px - pad_x * 2.0).max(280.0);

        let frame_chrome_bg = if app.settings.ambient_glow {
            palette.sidebar_bg
        } else {
            palette.sidebar_bg.opacity(1.0)
        };

        // Mode Desktop / Tablette : lecteur ouvert DANS le shell à côté du rail replié 68 px
        // → [Rail fermé 68px | Lecteur ouvert | Panneau File d'attente flottant]
        // Rayon concentrique exact : fenêtre 20 px − gouttière 8 px = panneau incrusté 12 px.
        if app.now_playing_open {
            let np_stage_w = pane_width_px;
            let np_stage_h = (viewport_h - csd_inset - 40.0 - 10.0).max(360.0);
            let inset_pane_r = Radii::CARD;
            let pane_inner_r = (inset_pane_r - 1.0).max(0.0);

            div()
                .relative()
                .flex_1()
                .min_h_0()
                .w_full()
                .rounded_b(px(inner_r))
                .bg(frame_chrome_bg)
                .pr(px(8.0))
                .pb(px(8.0))
                .flex()
                .flex_row()
                .child(render_sidebar(app, layout, inner_r, &palette, cx))
                .child(
                    div()
                        .relative()
                        .flex_1()
                        .min_w_0()
                        .h_full()
                        .overflow_hidden()
                        .rounded(px(inset_pane_r))
                        .border_1()
                        .border_color(palette.border)
                        .flex()
                        .flex_col()
                        .child(blurred_backdrop_layer(
                            app.blurred_backdrop.as_ref(),
                            &palette,
                            palette.now_playing_veil,
                            true,
                            pane_inner_r,
                        ))
                        .child(views::now_playing::render_now_playing_view(
                            app,
                            layout,
                            np_stage_w,
                            np_stage_h,
                            pane_inner_r,
                            &palette,
                            cx,
                        )),
                )
                .into_any_element()
        } else {
        // Masquer le lecteur flottant en recherche mobile (mode mini) ET sur la page Paramètres
        let mobile_search_active =
            is_mobile && (app.mobile_search_open || !app.search_query.trim().is_empty());
        let on_settings_page =
            app.active_view == ActiveView::Settings && app.search_query.trim().is_empty();
        let show_player_bar = !mobile_search_active && !on_settings_page;

        // Dégagement bas adapté selon les barres réellement visibles
        let bottom_scroll_clearance = if is_mobile {
            if show_player_bar {
                164.0
            } else {
                88.0
            }
        } else if show_player_bar {
            104.0
        } else {
            28.0
        };

        let is_home_scrollable = app.search_query.trim().is_empty()
            && matches!(app.active_view, ActiveView::Home | ActiveView::MostPlayed)
            && !app.tracks.is_empty();

        let is_virtualized_view = if !app.search_query.trim().is_empty() {
            if app.search_filter != crate::app::SearchFilter::Tracks {
                false
            } else {
                let q = app.search_query.trim().to_lowercase();
                let count = app
                    .tracks
                    .iter()
                    .filter(|t| {
                        t.title.to_lowercase().contains(&q)
                            || t.artist.to_lowercase().contains(&q)
                            || t.album.to_lowercase().contains(&q)
                            || t.format.to_lowercase().contains(&q)
                    })
                    .count();
                count > VIRTUALIZE_THRESHOLD
            }
        } else {
            match app.active_view {
                ActiveView::Home | ActiveView::MostPlayed => !app.tracks.is_empty(),
                ActiveView::Albums => !app.albums.is_empty(),
                ActiveView::Favorites => {
                    app.tracks.iter().filter(|t| t.is_favorite).count() > VIRTUALIZE_THRESHOLD
                }
                _ => false,
            }
        };

        let base_pt = if is_mobile { 14.0 } else { 22.0 };

        let active_content = if !app.search_query.trim().is_empty() {
            views::home::render_search_view(app, layout, content_width_px, &palette, cx)
                .into_any_element()
        } else {
            match &app.active_view {
                ActiveView::Home => views::home::render_home_view(
                    app,
                    layout,
                    base_pt,
                    bottom_scroll_clearance,
                    &palette,
                    cx,
                )
                .into_any_element(),
                ActiveView::MostPlayed => views::home::render_most_played_view(
                    app,
                    layout,
                    base_pt,
                    bottom_scroll_clearance,
                    &palette,
                    cx,
                )
                .into_any_element(),
                ActiveView::Albums => views::albums::render_albums_view(
                    app,
                    layout,
                    content_width_px,
                    &palette,
                    cx,
                )
                .into_any_element(),
                ActiveView::AlbumDetail(key) => {
                    views::albums::render_album_detail_view(app, key, layout, &palette, cx)
                        .into_any_element()
                }
                ActiveView::Favorites => {
                    views::favorites::render_favorites_view(app, layout, &palette, cx)
                        .into_any_element()
                }
                ActiveView::Playlists => {
                    views::playlists::render_playlists_view(
                        app,
                        layout,
                        content_width_px,
                        &palette,
                        cx,
                    )
                    .into_any_element()
                }
                ActiveView::PlaylistDetail(id) => {
                    views::playlists::render_playlist_detail_view(app, *id, layout, &palette, cx)
                        .into_any_element()
                }
                ActiveView::Settings => {
                    views::settings::render_settings_view(app, layout, &palette, cx)
                        .into_any_element()
                }
            }
        };

        let page_anim_key = app.page_anim_epoch;
        let outer_top_pad = if is_home_scrollable { 0.0 } else { base_pt };

        let body_slot = if is_virtualized_view {
            div()
                .size_full()
                .px(px(pad_x))
                .pt(px(outer_top_pad))
                .pb_0()
                .flex()
                .flex_col()
                .child(
                    div()
                        .flex_1()
                        .min_h_0()
                        .w_full()
                        .max_w(px(1020.0))
                        .mx_auto()
                        .flex()
                        .flex_col()
                        .child(active_content),
                )
                .with_animation(
                    ("page-enter-v", page_anim_key),
                    Animation::new(Duration::from_millis(220)).with_easing(ease_out_quint()),
                    move |el, t| {
                        el.opacity(0.22 + 0.78 * t)
                            .pt(px(outer_top_pad + (1.0 - t) * 10.0))
                    },
                )
                .into_any_element()
        } else {
            div()
                .id("main-view-scroll")
                .size_full()
                .overflow_y_scroll()
                .px(px(pad_x))
                .pt(px(base_pt))
                .pb_0()
                .child(
                    div()
                        .w_full()
                        .max_w(px(1020.0))
                        .mx_auto()
                        .pb(px(bottom_scroll_clearance))
                        .child(active_content)
                        .with_animation(
                            ("page-enter-s", page_anim_key),
                            Animation::new(Duration::from_millis(220))
                                .with_easing(ease_out_quint()),
                            |el, t| el.opacity(0.22 + 0.78 * t).pt(px((1.0 - t) * 10.0)),
                        ),
                )
                .into_any_element()
        };

        // Fond de la zone de contenu : teinté WCAG AA en laissant filtrer légèrement
        // le flou velouté de la pochette active. Sur Bureau/Tablette, la zone de contenu
        // s'incruste dans le cadre unifié barre haute + rail avec 4 coins circulaires nets (16 px).
        let content_pane_bg = if app.settings.ambient_glow {
            palette.window_bg.opacity(0.86)
        } else {
            palette.window_bg
        };

        div()
            .relative()
            .flex_1()
            .min_h_0()
            .w_full()
            .when(!is_mobile, |d| {
                d.rounded_b(px(inner_r))
                    .bg(frame_chrome_bg)
                    .pr(px(8.0))
                    .pb(px(8.0))
            })
            .flex()
            .flex_row()
            .when(!is_mobile, |d| {
                d.child(render_sidebar(app, layout, inner_r, &palette, cx))
            })
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .overflow_hidden()
                    .when(!is_mobile, |d| {
                        d.rounded(px(Radii::CARD))
                            .border_1()
                            .border_color(palette.border)
                    })
                    .when(is_mobile, |d| d.rounded_b(px(inner_r)))
                    .bg(content_pane_bg)
                    .flex()
                    .flex_col()
                    // En mode rail replié (Tablette ou Desktop replié), afficher le champ de recherche
                    // en haut uniquement quand la recherche est activée ; sur Mobile, c'est le rond loupe bas !
                    .when(
                        !is_mobile
                            && is_collapsed_rail
                            && (app.active_input == ActiveInput::Search
                                || !app.search_query.is_empty()),
                        |d| {
                            d.child(
                                div()
                                    .px(px(pad_x))
                                    .pt(px(12.0))
                                    .pb(px(4.0))
                                    .child(render_search_field(app, &palette, true, cx))
                                    .with_animation(
                                        ("rail-search-appear", app.search_anim_epoch),
                                        Animation::new(Duration::from_millis(220))
                                            .with_easing(ease_out_quint()),
                                        move |el, t| {
                                            el.opacity(0.15 + 0.85 * t)
                                                .pt(px(12.0 * t))
                                                .pr(px(pad_x + (1.0 - t) * 120.0))
                                        },
                                    ),
                            )
                        },
                    )
                    // Scène étendue (`extendBody`) : la page défile en plein cadre jusque derrière
                    // le dock lecteur et la barre basse mobile, dont les conteneurs restent 100 % transparents.
                    .child(
                        div()
                            .relative()
                            .flex_1()
                            .min_h_0()
                            .w_full()
                            .child(body_slot)
                            .when(show_player_bar || is_mobile, |d| {
                                d.child(
                                    div()
                                        .absolute()
                                        .bottom_0()
                                        .left_0()
                                        .right_0()
                                        .flex()
                                        .flex_col()
                                        .when(show_player_bar, |overlay| {
                                            overlay.child(
                                                div()
                                                    .w_full()
                                                    .child(render_player_bar(
                                                        app,
                                                        layout,
                                                        pane_width_px,
                                                        &palette,
                                                        cx,
                                                    ))
                                                    .with_animation(
                                                        (
                                                            "dock-enter",
                                                            usize::from(is_mobile),
                                                        ),
                                                        Animation::new(Duration::from_millis(200))
                                                            .with_easing(ease_out_quint()),
                                                        |el, t| {
                                                            el.opacity(0.2 + 0.8 * t)
                                                                .mb(px((1.0 - t) * -10.0))
                                                        },
                                                    ),
                                            )
                                        })
                                        .when(is_mobile, |overlay| {
                                            overlay.child(render_mobile_bottom_nav(
                                                app, &palette, cx,
                                            ))
                                        }),
                                )
                            }),
                    ),
            )
            .into_any_element()
        }
    };

    // Flou velouté véritable façon Gapless :
    // - Sur Mobile lecteur ouvert : flou plein cadre + voile léger (barre haute transparente fusionnée).
    // - En bibliothèque & lecteur dans le shell (si ambient_glow actif) : flou sous-jacent homogène
    //   sous le rail et la barre haute, tandis que la zone de contenu/lecteur incrustée a sa propre couche.
    let show_blur = (app.now_playing_open && is_mobile) || app.settings.ambient_glow;
    let backdrop_veil = if app.now_playing_open && is_mobile {
        palette.now_playing_veil
    } else {
        transparent_black()
    };

    let inner_root = div()
        .image_cache(app.image_cache.clone())
        .id("sonydy-root")
        .relative()
        .size_full()
        .rounded(px(inner_r))
        .font_family(BRAND_FONT_FAMILY)
        .flex()
        .flex_col()
        .text_color(palette.text_primary)
        .track_focus(&app.focus_handle)
        .on_key_down(cx.listener(SonydyApp::handle_key_down))
        .on_click(cx.listener(|this, _, window, cx| {
            this.focus_handle.focus(window);
            if matches!(
                this.active_input,
                ActiveInput::Search | ActiveInput::QueueSearch
            ) {
                this.active_input = ActiveInput::None;
                if this.search_query.is_empty() {
                    this.mobile_search_open = false;
                }
                cx.notify();
            }
        }))
        .child(blurred_backdrop_layer(
            app.blurred_backdrop.as_ref(),
            &palette,
            backdrop_veil,
            show_blur,
            inner_r,
        ))
        .child(render_titlebar(app, layout, inner_r, &palette, cx))
        .child(content_body)
        .when_some(modal_layer, |d, modal| d.child(modal))
        // Toast discret : apparition fluide, clic pour fermer, bouton « Annuler » si réversible
        .when_some(toast_data, |d, (msg, has_undo)| {
            let undo_hover = palette.accent_soft;
            d.child(
                div()
                    .id("sonydy-toast")
                    .absolute()
                    .top(px(52.0))
                    .right(px(16.0))
                    .max_w(px(440.0))
                    .cursor_pointer()
                    .on_click(cx.listener(|this, _, _, cx| {
                        cx.stop_propagation();
                        this.toast = None;
                        cx.notify();
                    }))
                    .child(
                        glass_elevated(&palette)
                            .px(px(15.0))
                            .py(px(9.0))
                            .rounded(px(Radii::PANEL))
                            .border_color(palette.tinted_border)
                            .flex()
                            .items_center()
                            .gap(px(12.0))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .text_size(px(12.8))
                                    .font_weight(gpui::FontWeight::MEDIUM)
                                    .text_color(palette.text_primary)
                                    .child(msg),
                            )
                            .when(has_undo, |d| {
                                d.child(
                                    div()
                                        .id("sonydy-toast-undo")
                                        .flex_shrink_0()
                                        .px(px(10.0))
                                        .py(px(4.0))
                                        .rounded(px(Radii::PILL))
                                        .bg(palette.tinted_bg)
                                        .border_1()
                                        .border_color(palette.tinted_border)
                                        .text_size(px(12.0))
                                        .font_weight(gpui::FontWeight::SEMIBOLD)
                                        .text_color(palette.accent)
                                        .cursor_pointer()
                                        .hover(move |s| s.bg(undo_hover))
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            cx.stop_propagation();
                                            this.trigger_undo();
                                            cx.notify();
                                        }))
                                        .child("Annuler"),
                                )
                            })
                            .with_animation(
                                ("toast-appear", app.toast_anim_epoch),
                                Animation::new(Duration::from_millis(190))
                                    .with_easing(ease_out_quint()),
                                |el, t| el.opacity(0.15 + 0.85 * t).mt(px((1.0 - t) * -10.0)),
                            ),
                    ),
            )
        });

    wrap_in_window_frame(inner_root, &palette, window)
}
