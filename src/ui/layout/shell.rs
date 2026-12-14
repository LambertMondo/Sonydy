use crate::app::{ActiveInput, ActiveView, HomeTab, SonydyApp};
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
use gpui::{div, prelude::*, px, Context, IntoElement, Window};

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
    let toast_msg = app.toast.as_ref().map(|(m, _)| m.clone());

    let content_body = if app.now_playing_open {
        // Vue En cours de lecture EXCLUSIVE : fond 100 % opaque flouté sur la pochette active
        let stage_w = (viewport_w - csd_inset).max(320.0);
        let stage_h = (viewport_h - csd_inset - 40.0).max(360.0);
        views::now_playing::render_now_playing_view(
            app, layout, stage_w, stage_h, inner_r, &palette, cx,
        )
        .into_any_element()
    } else {
        let is_mobile = layout == LayoutMode::Mobile;
        let is_collapsed_rail =
            layout == LayoutMode::Tablet || (layout == LayoutMode::Desktop && app.sidebar_collapsed);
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
        let pane_width_px = (viewport_w - csd_inset - sidebar_w).max(320.0);
        let content_width_px = (pane_width_px - pad_x * 2.0).max(280.0);

        let is_virtualized_view = if !app.search_query.trim().is_empty() {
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
        } else {
            match app.active_view {
                ActiveView::Home => {
                    let active_len = match app.home_tab {
                        HomeTab::AllTracks => app.all_track_ids.len(),
                        HomeTab::MostPlayed => app.most_played_ids.len(),
                    };
                    active_len > VIRTUALIZE_THRESHOLD
                }
                ActiveView::Albums => !app.albums.is_empty(),
                ActiveView::Favorites => {
                    app.tracks.iter().filter(|t| t.is_favorite).count() > VIRTUALIZE_THRESHOLD
                }
                _ => false,
            }
        };

        let active_content = if !app.search_query.trim().is_empty() {
            views::home::render_search_view(app, layout, content_width_px, &palette, cx)
                .into_any_element()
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

        // Dégagement bas (`shellBottomInset` façon CamerInd) pour permettre aux derniers éléments
        // de défiler complètement au-dessus du dock lecteur et de la barre flottante mobile.
        let bottom_scroll_clearance = if is_mobile { 164.0 } else { 104.0 };

        let body_slot = if is_virtualized_view {
            div()
                .size_full()
                .px(px(pad_x))
                .pt(px(if is_mobile { 14.0 } else { 22.0 }))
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
                .into_any_element()
        } else {
            div()
                .id("main-view-scroll")
                .size_full()
                .overflow_y_scroll()
                .px(px(pad_x))
                .pt(px(if is_mobile { 14.0 } else { 22.0 }))
                .pb_0()
                .child(
                    div()
                        .w_full()
                        .max_w(px(1020.0))
                        .mx_auto()
                        .pb(px(bottom_scroll_clearance))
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
                                    .child(render_search_field(app, &palette, true, cx)),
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
                            .child(
                                div()
                                    .absolute()
                                    .bottom_0()
                                    .left_0()
                                    .right_0()
                                    .flex()
                                    .flex_col()
                                    .child(render_player_bar(
                                        app,
                                        layout,
                                        pane_width_px,
                                        &palette,
                                        cx,
                                    ))
                                    .when(is_mobile, |d| {
                                        d.child(render_mobile_bottom_nav(app, &palette, cx))
                                    }),
                            ),
                    ),
            )
            .into_any_element()
    };

    // « The Clean Aperture » : flou gaussien immersif en vue En cours de lecture,
    // papier teinté WCAG AA / noir OLED net en bibliothèque pour une lisibilité parfaite.
    let show_blur = app.now_playing_open;
    let backdrop_veil = palette.now_playing_veil;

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
        // Toast façon `AppSnackbar` CamerInd : en verre, bordure accent, clic pour fermer (4 s)
        .when_some(toast_msg, |d, msg| {
            d.child(
                div()
                    .id("sonydy-toast")
                    .absolute()
                    .top(px(52.0))
                    .right(px(16.0))
                    .max_w(px(420.0))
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
                            .text_size(px(12.8))
                            .font_weight(gpui::FontWeight::MEDIUM)
                            .text_color(palette.text_primary)
                            .child(msg),
                    ),
            )
        });

    wrap_in_window_frame(inner_root, &palette, window)
}
