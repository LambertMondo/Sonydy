use crate::app::SonydyApp;
use crate::models::track::format_total_minutes;
use crate::theme::{PageFamily, ThemePalette};
use crate::ui::components::button::{icon_svg, primary_button, tinted_button};
use crate::ui::components::glass_panel::family_badge;
use crate::ui::components::track_row::{
    render_track_list, render_virtualized_track_list, TrackRowOptions,
};
use crate::ui::layout::LayoutMode;
use crate::ui::views::home::VIRTUALIZE_THRESHOLD;
use gpui::{div, prelude::*, px, Context, IntoElement};
use std::rc::Rc;

pub fn render_favorites_view(
    app: &SonydyApp,
    layout: LayoutMode,
    palette: &ThemePalette,
    cx: &mut Context<SonydyApp>,
) -> impl IntoElement {
    let scale = app.font_scale();
    let is_mobile = layout == LayoutMode::Mobile;
    let title_size = match layout {
        LayoutMode::Mobile => 21.,
        LayoutMode::Wide => 32.,
        _ => 25.,
    };
    let fav_ids = Rc::new(app.favorite_track_ids());
    let is_virtualized = fav_ids.len() > VIRTUALIZE_THRESHOLD;
    let total_secs: f64 = fav_ids
        .iter()
        .filter_map(|&id| app.track_by_id(id))
        .map(|t| t.duration_secs)
        .sum();
    let first_id = fav_ids.first().copied();
    let queue_play = Rc::clone(&fav_ids);
    let queue_shuffle = Rc::clone(&fav_ids);

    div()
        .when(is_virtualized, |d| d.flex_1().min_h_0())
        .w_full()
        .flex()
        .flex_col()
        .gap(px(if is_mobile { 12.0 } else { 14.0 }))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .flex_wrap()
                .gap(px(12.0))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(2.0))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(10.0))
                                .child(
                                    div()
                                        .text_size(px(title_size * scale))
                                        .font_weight(gpui::FontWeight::EXTRA_BOLD)
                                        .text_color(palette.text_primary)
                                        .child(crate::i18n::tr("Favoris", "Favorites")),
                                )
                                .child(family_badge(
                                    format!("{}", fav_ids.len()),
                                    PageFamily::Favorites,
                                    palette,
                                )),
                        )
                        .child(
                            div()
                                .text_size(px(12.6 * scale))
                                .text_color(palette.text_secondary)
                                .child(crate::tf!("{} morceaux aimés · {}", "{} liked tracks · {}",
                                    fav_ids.len(),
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
                                    crate::i18n::tr("Tout lire", "Play all"),
                                    palette,
                                )
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    cx.stop_propagation();
                                    this.play_track(tid, Some((*queue_play).clone()));
                                    cx.notify();
                                })),
                            )
                            .child(
                                tinted_button(
                                    "fav-shuffle",
                                    Some("icons/shuffle.svg"),
                                    crate::i18n::tr("Aléatoire", "Shuffle"),
                                    palette,
                                )
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    cx.stop_propagation();
                                    this.start_shuffled_playback((*queue_shuffle).clone());
                                    cx.notify();
                                })),
                            ),
                    )
                }),
        )
        .child(if fav_ids.is_empty() {
            div().w_full()
                .p(px(42.0))
                .flex()
                .flex_col()
                .items_center()
                .gap(px(10.0))
                .child(icon_svg("icons/heart.svg", 34.0, palette.accent))
                .child(
                    div()
                        .text_size(px(15.5 * scale))
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(palette.text_primary)
                        .child(crate::i18n::tr("Aucun favori pour l'instant", "No favorites yet")),
                )
                .child(
                    div()
                        .text_size(px(13.2))
                        .text_color(palette.text_secondary)
                        .child(
                            crate::i18n::tr("Cliquez sur le cœur d'un morceau pour le retrouver instantanément ici.", "Click the heart on a track to find it here."),
                        ),
                )
                .into_any_element()
        } else if is_virtualized {
            render_virtualized_track_list(
                app,
                "favorites-virtual-list",
                Rc::clone(&fav_ids),
                TrackRowOptions {
                    show_rank: false,
                    playlist_id: None,
                    context_queue: fav_ids,
                },
                layout,
                palette,
                cx,
            )
            .into_any_element()
        } else {
            let fav_tracks: Vec<_> = fav_ids
                .iter()
                .filter_map(|&id| app.track_by_id(id))
                .collect();
            render_track_list(
                app,
                &fav_tracks,
                TrackRowOptions {
                    show_rank: false,
                    playlist_id: None,
                    context_queue: fav_ids,
                },
                layout,
                palette,
                cx,
            )
            .into_any_element()
        })
}
