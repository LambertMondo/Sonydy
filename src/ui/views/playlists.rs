use crate::app::{ActiveView, SonydyApp};
use crate::models::track::format_total_minutes;
use crate::theme::{PageFamily, Radii, ThemePalette};
use crate::ui::components::artwork::artwork_box;
use crate::ui::components::button::{glass_button, icon_button, icon_svg, primary_button};
use crate::ui::components::glass_panel::{family_badge, glass_card};
use crate::ui::components::track_row::{render_track_list, TrackRowOptions};
use crate::ui::layout::LayoutMode;
use gpui::{div, point, prelude::*, px, BoxShadow, Context, IntoElement};
use std::rc::Rc;

pub fn render_playlists_view(
    app: &SonydyApp,
    layout: LayoutMode,
    content_width_px: f32,
    palette: &ThemePalette,
    cx: &mut Context<SonydyApp>,
) -> impl IntoElement {
    let scale = app.font_scale();
    let is_mobile = layout == LayoutMode::Mobile;
    let avail_w = content_width_px.min(1020.0).max(280.0);
    let gap = if is_mobile { 12.0 } else { 16.0 };
    let min_card_w = if is_mobile { 154.0 } else { 205.0 };
    let cols = (((avail_w + gap) / (min_card_w + gap)).floor() as usize).clamp(2, 4);
    let card_w = ((avail_w - gap * (cols as f32 - 1.0)) / cols as f32)
        .floor()
        .max(140.0);
    let tile = ((card_w - 26.0 - 4.0) / 2.0).floor().max(52.0);

    let mut grid = div().flex().flex_wrap().gap(px(gap));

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
        let hover_border = palette.border_hover;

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
            .w(px(tile * 2.0 + 4.0))
            .h(px(tile * 2.0 + 4.0))
            .rounded(px(14.0))
            .overflow_hidden()
            .flex()
            .flex_col()
            .gap(px(4.0))
            .child(
                div()
                    .flex()
                    .gap(px(4.0))
                    .child(artwork_box(covers[0].0.as_ref(), &covers[0].1, tile, 8.0, palette))
                    .child(artwork_box(covers[1].0.as_ref(), &covers[1].1, tile, 8.0, palette)),
            )
            .child(
                div()
                    .flex()
                    .gap(px(4.0))
                    .child(artwork_box(covers[2].0.as_ref(), &covers[2].1, tile, 8.0, palette))
                    .child(artwork_box(covers[3].0.as_ref(), &covers[3].1, tile, 8.0, palette)),
            );

        let mut card = div()
            .id(("pl-card", pl_id as usize))
            .w(px(card_w))
            .flex_shrink_0()
            .p(px(12.0))
            .rounded(px(Radii::CARD))
            .bg(palette.surface)
            .border_1()
            .border_color(palette.border)
            .flex()
            .flex_col()
            .gap(px(10.0))
            .cursor_pointer()
            .hover(move |s| s.border_color(hover_border))
            .on_click(cx.listener(move |this, _, _, cx| {
                cx.stop_propagation();
                this.navigate(ActiveView::PlaylistDetail(pl_id));
                cx.notify();
            }));

        if !palette.no_shadows {
            card = card.shadow(vec![BoxShadow {
                color: palette.shadow_color,
                offset: point(px(0.0), px(2.0)),
                blur_radius: px(10.0),
                spread_radius: px(0.0),
            }]);
        }

        grid = grid.child(card
                .child(collage)
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(2.0))
                        .child(
                            div()
                                .text_size(px(14.8 * scale))
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .text_color(palette.text_primary)
                                .truncate()
                                .child(pl.name.clone()),
                        )
                        .child(
                            div()
                                .text_size(px(12.2 * scale))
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
                                .text_size(px(11.8))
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
                                    28.0,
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
                                .flex()
                                .items_center()
                                .gap(px(10.0))
                                .child(
                                    div()
                                        .text_size(px((if is_mobile { 22.0 } else { 26.0 }) * scale))
                                        .font_weight(gpui::FontWeight::EXTRA_BOLD)
                                        .text_color(palette.text_primary)
                                        .child("Playlists"),
                                )
                                .child(family_badge(
                                    format!("{}", app.playlists.len()),
                                    PageFamily::Playlists,
                                    palette,
                                )),
                        )
                        .child(
                            div()
                                .text_size(px(13.4 * scale))
                                .text_color(palette.text_secondary)
                                .child(format!(
                                    "{} playlists enregistrées localement",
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
                        cx.stop_propagation();
                        this.open_create_playlist_modal();
                        cx.notify();
                    })),
                ),
        )
        .child(if app.playlists.is_empty() {
            glass_card(palette)
                .p(px(36.0))
                .flex()
                .flex_col()
                .items_center()
                .gap(px(10.0))
                .child(icon_svg("icons/playlist.svg", 32.0, palette.text_muted))
                .child(
                    div()
                        .text_size(px(15.0))
                        .font_weight(gpui::FontWeight::MEDIUM)
                        .text_color(palette.text_primary)
                        .child("Créez votre première playlist"),
                )
                .child(
                    div()
                        .text_size(px(13.2))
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
    layout: LayoutMode,
    palette: &ThemePalette,
    cx: &mut Context<SonydyApp>,
) -> impl IntoElement {
    let scale = app.font_scale();
    let is_mobile = layout == LayoutMode::Mobile;
    let Some(pl) = app.playlists.iter().find(|p| p.id == playlist_id).cloned() else {
        return render_playlists_view(app, layout, 960.0, palette, cx).into_any_element();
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
        .gap(px(20.0))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(
                    glass_button(
                        "pl-detail-back",
                        Some("icons/chevron-left.svg"),
                        "Playlists",
                        palette,
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        cx.stop_propagation();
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
                        cx.stop_propagation();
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
                                .child("PLAYLIST"),
                        )
                        .child(
                            div()
                                .text_size(px((if is_mobile { 22.0 } else { 28.0 }) * scale))
                                .font_weight(gpui::FontWeight::BOLD)
                                .text_color(palette.text_primary)
                                .child(pl.name.clone()),
                        )
                        .child(
                            div()
                                .text_size(px(13.4 * scale))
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
                            "Lire",
                            palette,
                        )
                        .on_click(cx.listener(move |this, _, _, cx| {
                            cx.stop_propagation();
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
                context_queue: Rc::new(queue_list),
            },
            layout,
            palette,
            cx,
        ))
        .into_any_element()
}
