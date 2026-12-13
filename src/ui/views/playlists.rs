use crate::app::{ActiveView, SonydyApp};
use crate::models::track::format_total_minutes;
use crate::theme::ThemePalette;
use crate::ui::components::artwork::artwork_box;
use crate::ui::components::button::{glass_button, icon_button, icon_svg, primary_button};
use crate::ui::components::glass_panel::glass_card;
use crate::ui::components::track_row::{render_track_list, TrackRowOptions};
use gpui::{div, point, prelude::*, px, BoxShadow, Context, IntoElement};

pub fn render_playlists_view(
    app: &SonydyApp,
    palette: &ThemePalette,
    cx: &mut Context<SonydyApp>,
) -> impl IntoElement {
    let scale = app.font_scale();

    let mut grid = div().flex().flex_wrap().gap(px(16.0));
    for pl in &app.playlists {
        let pl_id = pl.id;
        let tracks: Vec<_> = pl
            .track_ids
            .iter()
            .filter_map(|&id| app.track_by_id(id).cloned())
            .collect();
        let total_secs: f64 = tracks.iter().map(|t| t.duration_secs).sum();
        let first_id = tracks.first().map(|t| t.id);
        let queue = pl.track_ids.clone();
        let hover_bg = palette.surface_elevated;
        let border_strong = palette.border_strong;

        // Mosaïque 2x2 de pochettes de la playlist
        let mut covers: Vec<(Option<std::path::PathBuf>, String)> = tracks
            .iter()
            .take(4)
            .map(|t| (t.artwork_path.clone(), t.album.clone()))
            .collect();
        while covers.len() < 4 {
            let idx = covers.len();
            covers.push((None, format!("{}-{}", pl.name, idx)));
        }

        let collage = div()
            .w(px(216.0))
            .h(px(136.0))
            .rounded(px(11.0))
            .overflow_hidden()
            .flex()
            .flex_col()
            .gap(px(4.0))
            .child(
                div()
                    .flex_1()
                    .flex()
                    .gap(px(4.0))
                    .child(artwork_box(covers[0].0.as_ref(), &covers[0].1, 106.0, 6.0, palette))
                    .child(artwork_box(covers[1].0.as_ref(), &covers[1].1, 106.0, 6.0, palette)),
            )
            .child(
                div()
                    .flex_1()
                    .flex()
                    .gap(px(4.0))
                    .child(artwork_box(covers[2].0.as_ref(), &covers[2].1, 106.0, 6.0, palette))
                    .child(artwork_box(covers[3].0.as_ref(), &covers[3].1, 106.0, 6.0, palette)),
            );

        grid = grid.child(
            div()
                .id(("pl-card", pl_id as usize))
                .w(px(244.0))
                .p(px(14.0))
                .rounded(px(18.0))
                .bg(palette.surface)
                .border_1()
                .border_color(palette.border)
                .shadow(vec![BoxShadow {
                    color: palette.shadow_color,
                    offset: point(px(0.0), px(8.0)),
                    blur_radius: px(22.0),
                    spread_radius: px(0.0),
                }])
                .flex()
                .flex_col()
                .gap(px(12.0))
                .cursor_pointer()
                .hover(move |s| s.bg(hover_bg).border_color(border_strong))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.navigate(ActiveView::PlaylistDetail(pl_id));
                    cx.notify();
                }))
                .child(collage)
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(3.0))
                        .child(
                            div()
                                .text_size(px(15.5 * scale))
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .text_color(palette.text_primary)
                                .truncate()
                                .child(pl.name.clone()),
                        )
                        .child(
                            div()
                                .text_size(px(12.5 * scale))
                                .text_color(palette.text_secondary)
                                .truncate()
                                .child(if pl.description.is_empty() {
                                    "Playlist locale".to_string()
                                } else {
                                    pl.description.clone()
                                }),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .text_size(px(12.0))
                                .text_color(palette.text_muted)
                                .child(format!(
                                    "{} titres · {}",
                                    tracks.len(),
                                    format_total_minutes(total_secs)
                                )),
                        )
                        .when_some(first_id, |d, tid| {
                            d.child(
                                icon_button(
                                    ("pl-card-play", pl_id as usize),
                                    "icons/play.svg",
                                    14.0,
                                    30.0,
                                    palette.accent,
                                    palette,
                                )
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    cx.stop_propagation();
                                    this.play_track(tid, Some(queue.clone()));
                                    cx.notify();
                                })),
                            )
                        }),
                ),
        );
    }

    div()
        .flex()
        .flex_col()
        .gap(px(22.0))
        .child(
            div()
                .flex()
                .items_end()
                .justify_between()
                .flex_wrap()
                .gap(px(14.0))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(4.0))
                        .child(
                            div()
                                .text_size(px(11.5))
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .text_color(palette.accent)
                                .child("VOS AMBIANCES"),
                        )
                        .child(
                            div()
                                .text_size(px(28.0 * scale))
                                .font_weight(gpui::FontWeight::BOLD)
                                .text_color(palette.text_primary)
                                .child("Playlists"),
                        )
                        .child(
                            div()
                                .text_size(px(13.8 * scale))
                                .text_color(palette.text_secondary)
                                .child(format!(
                                    "{} playlists enregistrées localement en SQLite",
                                    app.playlists.len()
                                )),
                        ),
                )
                .child(
                    primary_button(
                        "pl-create-btn",
                        Some("icons/plus.svg"),
                        "Nouvelle playlist",
                        palette,
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.open_create_playlist_modal();
                        cx.notify();
                    })),
                ),
        )
        .child(if app.playlists.is_empty() {
            glass_card(palette)
                .p(px(44.0))
                .flex()
                .flex_col()
                .items_center()
                .gap(px(12.0))
                .child(icon_svg("icons/playlist.svg", 34.0, palette.text_muted))
                .child(
                    div()
                        .text_size(px(15.0))
                        .font_weight(gpui::FontWeight::MEDIUM)
                        .text_color(palette.text_primary)
                        .child("Créez votre première playlist"),
                )
                .child(
                    div()
                        .text_size(px(13.5))
                        .text_color(palette.text_secondary)
                        .child("Organisez vos morceaux par moment d'écoute et ajoutez-y des titres en un clic."),
                )
                .into_any_element()
        } else {
            grid.into_any_element()
        })
}

pub fn render_playlist_detail_view(
    app: &SonydyApp,
    playlist_id: i64,
    palette: &ThemePalette,
    cx: &mut Context<SonydyApp>,
) -> impl IntoElement {
    let scale = app.font_scale();
    let Some(pl) = app.playlists.iter().find(|p| p.id == playlist_id).cloned() else {
        return render_playlists_view(app, palette, cx).into_any_element();
    };

    let tracks: Vec<_> = pl
        .track_ids
        .iter()
        .filter_map(|&id| app.track_by_id(id).cloned())
        .collect();
    let total_secs: f64 = tracks.iter().map(|t| t.duration_secs).sum();
    let first_id = tracks.first().map(|t| t.id);
    let queue_play = pl.track_ids.clone();
    let queue_list = pl.track_ids.clone();

    div()
        .flex()
        .flex_col()
        .gap(px(22.0))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(
                    glass_button(
                        "pl-detail-back",
                        Some("icons/chevron-left.svg"),
                        "Toutes les playlists",
                        palette,
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.navigate(ActiveView::Playlists);
                        cx.notify();
                    })),
                )
                .child(
                    glass_button(
                        "pl-detail-delete",
                        Some("icons/trash.svg"),
                        "Supprimer",
                        palette,
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.delete_playlist(playlist_id);
                        cx.notify();
                    })),
                ),
        )
        .child(
            div()
                .flex()
                .items_end()
                .justify_between()
                .flex_wrap()
                .gap(px(14.0))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(4.0))
                        .child(
                            div()
                                .text_size(px(11.5))
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .text_color(palette.accent)
                                .child("PLAYLIST"),
                        )
                        .child(
                            div()
                                .text_size(px(28.0 * scale))
                                .font_weight(gpui::FontWeight::BOLD)
                                .text_color(palette.text_primary)
                                .child(pl.name.clone()),
                        )
                        .child(
                            div()
                                .text_size(px(13.8 * scale))
                                .text_color(palette.text_secondary)
                                .child(format!(
                                    "{} · {} titres · {}",
                                    if pl.description.is_empty() {
                                        "Playlist personnalisée"
                                    } else {
                                        &pl.description
                                    },
                                    tracks.len(),
                                    format_total_minutes(total_secs)
                                )),
                        ),
                )
                .when_some(first_id, |d, tid| {
                    d.child(
                        primary_button(
                            "pl-detail-play",
                            Some("icons/play.svg"),
                            "Lire la playlist",
                            palette,
                        )
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.play_track(tid, Some(queue_play.clone()));
                            cx.notify();
                        })),
                    )
                }),
        )
        .child(render_track_list(
            app,
            &tracks,
            TrackRowOptions {
                show_rank: false,
                playlist_id: Some(playlist_id),
                context_queue: queue_list,
            },
            palette,
            cx,
        ))
        .into_any_element()
}
