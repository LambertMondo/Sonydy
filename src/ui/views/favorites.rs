use crate::app::SonydyApp;
use crate::models::track::format_total_minutes;
use crate::theme::ThemePalette;
use crate::ui::components::button::{glass_button, icon_svg, primary_button};
use crate::ui::components::glass_panel::glass_card;
use crate::ui::components::track_row::{render_track_list, TrackRowOptions};
use crate::ui::layout::LayoutMode;
use gpui::{div, prelude::*, px, Context, IntoElement};

pub fn render_favorites_view(
    app: &SonydyApp,
    layout: LayoutMode,
    palette: &ThemePalette,
    cx: &mut Context<SonydyApp>,
) -> impl IntoElement {
    let scale = app.font_scale();
    let is_mobile = layout == LayoutMode::Mobile;
    let favs = app.favorite_tracks();
    let total_secs: f64 = favs.iter().map(|t| t.duration_secs).sum();
    let queue: Vec<i64> = favs.iter().map(|t| t.id).collect();
    let first_id = queue.first().copied();
    let queue_play = queue.clone();
    let queue_shuffle = queue.clone();

    div()
        .flex()
        .flex_col()
        .gap(px(20.0))
        .child(
            div()
                .flex()
                .items_end()
                .justify_between()
                .flex_wrap()
                .gap(px(12.0))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(4.0))
                        .child(
                            div()
                                .text_size(px(11.0))
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .text_color(palette.accent)
                                .child("SÉLECTION PERSONNELLE"),
                        )
                        .child(
                            div()
                                .text_size(px((if is_mobile { 22.0 } else { 28.0 }) * scale))
                                .font_weight(gpui::FontWeight::BOLD)
                                .text_color(palette.text_primary)
                                .child("Favoris"),
                        )
                        .child(
                            div()
                                .text_size(px(13.4 * scale))
                                .text_color(palette.text_secondary)
                                .child(format!(
                                    "{} morceaux aimés · {}",
                                    favs.len(),
                                    format_total_minutes(total_secs)
                                )),
                        ),
                )
                .when_some(first_id, |d, tid| {
                    d.child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .child(
                                primary_button(
                                    "fav-play-all",
                                    Some("icons/play.svg"),
                                    "Tout lire",
                                    palette,
                                )
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    cx.stop_propagation();
                                    this.play_track(tid, Some(queue_play.clone()));
                                    cx.notify();
                                })),
                            )
                            .child(
                                glass_button(
                                    "fav-shuffle",
                                    Some("icons/shuffle.svg"),
                                    "Aléatoire",
                                    palette,
                                )
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    cx.stop_propagation();
                                    this.settings.shuffle = true;
                                    this.persist_settings();
                                    this.queue = queue_shuffle.clone();
                                    this.next_track();
                                    cx.notify();
                                })),
                            ),
                    )
                }),
        )
        .child(if favs.is_empty() {
            glass_card(palette)
                .p(px(36.0))
                .flex()
                .flex_col()
                .items_center()
                .gap(px(10.0))
                .child(icon_svg("icons/heart.svg", 32.0, palette.text_muted))
                .child(
                    div()
                        .text_size(px(15.0))
                        .font_weight(gpui::FontWeight::MEDIUM)
                        .text_color(palette.text_primary)
                        .child("Aucun favori pour l'instant"),
                )
                .child(
                    div()
                        .text_size(px(13.2))
                        .text_color(palette.text_secondary)
                        .child("Cliquez sur le cœur d'un morceau pour le retrouver instantanément ici."),
                )
                .into_any_element()
        } else {
            render_track_list(
                app,
                &favs,
                TrackRowOptions {
                    show_rank: false,
                    playlist_id: None,
                    context_queue: queue,
                },
                layout,
                palette,
                cx,
            )
            .into_any_element()
        })
}
