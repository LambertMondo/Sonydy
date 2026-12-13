use crate::app::{ActiveInput, ActiveView, SonydyApp};
use crate::ui::components::glass_panel::glass_elevated;
use crate::ui::components::modal::render_modals;
use crate::ui::layout::player_bar::render_player_bar;
use crate::ui::layout::sidebar::render_sidebar;
use crate::ui::views;
use gpui::{
    div, linear_color_stop, linear_gradient, prelude::*, px, Context, IntoElement, Window,
};

pub fn render_shell(
    app: &SonydyApp,
    _window: &mut Window,
    cx: &mut Context<SonydyApp>,
) -> impl IntoElement {
    let palette = app.palette();

    let active_content = if !app.search_query.trim().is_empty() {
        views::home::render_search_view(app, &palette, cx).into_any_element()
    } else {
        match &app.active_view {
            ActiveView::Home => views::home::render_home_view(app, &palette, cx).into_any_element(),
            ActiveView::Albums => {
                views::albums::render_albums_view(app, &palette, cx).into_any_element()
            }
            ActiveView::AlbumDetail(key) => {
                views::albums::render_album_detail_view(app, key, &palette, cx).into_any_element()
            }
            ActiveView::Favorites => {
                views::favorites::render_favorites_view(app, &palette, cx).into_any_element()
            }
            ActiveView::Playlists => {
                views::playlists::render_playlists_view(app, &palette, cx).into_any_element()
            }
            ActiveView::PlaylistDetail(id) => {
                views::playlists::render_playlist_detail_view(app, *id, &palette, cx)
                    .into_any_element()
            }
            ActiveView::Settings => {
                views::settings::render_settings_view(app, &palette, cx).into_any_element()
            }
        }
    };

    let modal_layer = render_modals(app, &palette, cx);
    let toast_msg = app.toast.as_ref().map(|(m, _)| m.clone());

    div()
        .id("sonydy-root")
        .relative()
        .size_full()
        .bg(palette.window_bg)
        .text_color(palette.text_primary)
        .track_focus(&app.focus_handle)
        .on_key_down(cx.listener(SonydyApp::handle_key_down))
        .on_click(cx.listener(|this, _, window, cx| {
            this.focus_handle.focus(window);
            if this.active_input == ActiveInput::Search && this.search_query.is_empty() {
                this.active_input = ActiveInput::None;
                cx.notify();
            }
        }))
        // Halo ambiant doux dérivé de la pochette en cours (couche glassy GPU)
        .when(app.settings.ambient_glow, |d| {
            d.child(
                div()
                    .absolute()
                    .inset_0()
                    .bg(linear_gradient(
                        130.0,
                        linear_color_stop(palette.ambient_primary, 0.0),
                        linear_color_stop(palette.ambient_secondary.opacity(0.0), 0.58),
                    )),
            )
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .bg(linear_gradient(
                        315.0,
                        linear_color_stop(palette.ambient_secondary, 0.0),
                        linear_color_stop(palette.ambient_primary.opacity(0.0), 0.52),
                    )),
            )
        })
        // Corps principal : Sidebar + Zone centrale + Dock flottant
        .child(
            div()
                .relative()
                .size_full()
                .flex()
                .flex_row()
                .child(render_sidebar(app, &palette, cx))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .h_full()
                        .flex()
                        .flex_col()
                        .child(
                            div()
                                .id("main-view-scroll")
                                .flex_1()
                                .min_h_0()
                                .overflow_y_scroll()
                                .px(px(32.0))
                                .pt(px(28.0))
                                .pb(px(28.0))
                                .child(
                                    div()
                                        .w_full()
                                        .max_w(px(1020.0))
                                        .mx_auto()
                                        .child(active_content),
                                ),
                        )
                        .child(render_player_bar(app, &palette, cx)),
                ),
        )
        // Vue immersive En cours de lecture
        .when(app.now_playing_open, |d| {
            d.child(views::now_playing::render_now_playing_overlay(
                app, &palette, cx,
            ))
        })
        // Modales (Nouvelle playlist / Ajouter à une playlist)
        .when_some(modal_layer, |d, modal| d.child(modal))
        // Toast discret en bas à droite
        .when_some(toast_msg, |d, msg| {
            d.child(
                div()
                    .absolute()
                    .top(px(18.0))
                    .right(px(24.0))
                    .child(
                        glass_elevated(&palette)
                            .px(px(16.0))
                            .py(px(9.0))
                            .rounded(px(999.0))
                            .text_size(px(13.0))
                            .font_weight(gpui::FontWeight::MEDIUM)
                            .text_color(palette.text_primary)
                            .child(msg),
                    ),
            )
        })
}
