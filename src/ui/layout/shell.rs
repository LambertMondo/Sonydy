use crate::app::{ActiveInput, ActiveView, SonydyApp};
use crate::ui::components::artwork::blurred_backdrop_layer;
use crate::ui::components::glass_panel::glass_elevated;
use crate::ui::components::modal::render_modals;
use crate::ui::layout::player_bar::render_player_bar;
use crate::ui::layout::sidebar::{
    render_mobile_bottom_nav, render_search_field, render_sidebar,
};
use crate::ui::layout::window_frame::{
    inner_window_rounding, render_titlebar, wrap_in_window_frame, LayoutMode,
};
use crate::ui::views;
use gpui::{div, prelude::*, px, Context, IntoElement, Window};

pub fn render_shell(
    app: &SonydyApp,
    window: &mut Window,
    cx: &mut Context<SonydyApp>,
) -> impl IntoElement {
    let palette = app.palette();
    let viewport_w = f32::from(window.viewport_size().width);
    let layout = LayoutMode::from_width(window.viewport_size().width);
    let inner_r = inner_window_rounding(window);
    let modal_layer = render_modals(app, layout, inner_r, &palette, cx);
    let toast_msg = app.toast.as_ref().map(|(m, _)| m.clone());

    let content_body = if app.now_playing_open {
        // Vue En cours de lecture EXCLUSIVE : rien n'est rendu derrière,
        // zéro interaction parasite possible, fond 100% flouté sur la pochette !
        views::now_playing::render_now_playing_view(app, layout, inner_r, &palette, cx)
            .into_any_element()
    } else {
        let is_mobile = layout == LayoutMode::Mobile;
        let pad_x = match layout {
            LayoutMode::Desktop => 30.0,
            LayoutMode::Tablet => 20.0,
            LayoutMode::Mobile => 14.0,
        };
        let sidebar_w = match layout {
            LayoutMode::Desktop => 244.0,
            LayoutMode::Tablet => 66.0,
            LayoutMode::Mobile => 0.0,
        };
        let content_width_px = (viewport_w - 28.0 - sidebar_w - pad_x * 2.0).max(320.0);

        // Vues virtualisées (Albums, Favoris, Recherche) gèrent leur propre `uniform_list`
        // borné à la hauteur du viewport ; les vues courtes/mixtes utilisent `main-view-scroll`.
        let is_virtualized_view = !app.search_query.trim().is_empty()
            || matches!(app.active_view, ActiveView::Albums | ActiveView::Favorites);

        let active_content = if !app.search_query.trim().is_empty() {
            views::home::render_search_view(app, layout, &palette, cx).into_any_element()
        } else {
            match &app.active_view {
                ActiveView::Home => {
                    views::home::render_home_view(app, layout, &palette, cx).into_any_element()
                }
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
                    views::playlists::render_playlists_view(app, layout, &palette, cx)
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

        let body_slot = if is_virtualized_view {
            div()
                .flex_1()
                .min_h_0()
                .w_full()
                .px(px(pad_x))
                .pt(px(if is_mobile { 12.0 } else { 24.0 }))
                .pb(px(12.0))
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
                .into_any_element()
        } else {
            div()
                .id("main-view-scroll")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .px(px(pad_x))
                .pt(px(if is_mobile { 12.0 } else { 24.0 }))
                .pb(px(20.0))
                .child(
                    div()
                        .w_full()
                        .max_w(px(1020.0))
                        .mx_auto()
                        .child(active_content),
                )
                .into_any_element()
        };

        div()
            .relative()
            .flex_1()
            .min_h_0()
            .w_full()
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
                    .flex()
                    .flex_col()
                    .when(
                        is_mobile
                            || (layout == LayoutMode::Tablet
                                && (app.active_input == ActiveInput::Search
                                    || !app.search_query.is_empty())),
                        |d| {
                            d.child(
                                div()
                                    .px(px(if is_mobile { 14.0 } else { 20.0 }))
                                    .pt(px(10.0))
                                    .pb(px(4.0))
                                    .child(render_search_field(app, &palette, true, cx)),
                            )
                        },
                    )
                    .child(body_slot)
                    .child(render_player_bar(app, layout, &palette, cx))
                    .when(is_mobile, |d| {
                        d.child(render_mobile_bottom_nav(app, inner_r, &palette, cx))
                    }),
            )
            .into_any_element()
    };

    let backdrop_veil = if app.now_playing_open {
        palette.now_playing_veil
    } else {
        palette.main_blur_veil
    };
    let show_blur = app.now_playing_open || app.settings.ambient_glow;

    let inner_root = div()
        .image_cache(app.image_cache.clone())
        .id("sonydy-root")
        .relative()
        .size_full()
        .rounded(px(inner_r))
        .flex()
        .flex_col()
        .text_color(palette.text_primary)
        .track_focus(&app.focus_handle)
        .on_key_down(cx.listener(SonydyApp::handle_key_down))
        .on_click(cx.listener(|this, _, window, cx| {
            this.focus_handle.focus(window);
            if this.active_input == ActiveInput::Search {
                this.active_input = ActiveInput::None;
                cx.notify();
            }
        }))
        // Fond 100% opaque flouté par flou gaussien (ObjectFit::Fill + coins strictement arrondis)
        .child(blurred_backdrop_layer(
            app.blurred_backdrop.as_ref(),
            &palette,
            backdrop_veil,
            show_blur,
            inner_r,
        ))
        // Barre de titre draggable & contrôles de fenêtre (coins hauts arrondis)
        .child(render_titlebar(app, layout, inner_r, &palette, cx))
        // Contenu principal ou Vue En cours exclusive
        .child(content_body)
        // Modales étanches (.occlude() + coins arrondis)
        .when_some(modal_layer, |d, modal| d.child(modal))
        // Toast discret
        .when_some(toast_msg, |d, msg| {
            d.child(
                div()
                    .absolute()
                    .top(px(52.0))
                    .right(px(18.0))
                    .child(
                        glass_elevated(&palette)
                            .px(px(15.0))
                            .py(px(8.0))
                            .rounded(px(999.0))
                            .text_size(px(12.8))
                            .font_weight(gpui::FontWeight::MEDIUM)
                            .text_color(palette.text_primary)
                            .child(msg),
                    ),
            )
        });

    wrap_in_window_frame(inner_root, &palette, window)
}
