use crate::app::{ActiveView, SonydyApp};
use crate::models::track::format_total_minutes;
use crate::models::Track;
use crate::theme::{PageFamily, Radii, ThemePalette};
use crate::ui::components::artwork::artwork_box;
use crate::ui::components::button::{
    danger_ghost_button, glass_button, icon_svg, primary_button, tinted_button,
};
use crate::ui::components::glass_panel::{family_badge, glass_card};
use crate::ui::components::track_row::{ellipsized_line, render_track_list, TrackRowOptions};
use crate::ui::layout::LayoutMode;
use gpui::{div, point, prelude::*, px, BoxShadow, Context, Div, IntoElement};
use std::rc::Rc;

/// 2×2 mosaic for the Playlists grid.
fn playlist_mosaic(
    tracks: &[&Track],
    seed_name: &str,
    total_size: f32,
    palette: &ThemePalette,
) -> Div {
    let gap = 4.0;
    let tile = ((total_size - gap) / 2.0).floor().max(48.0);
    let exact = tile * 2.0 + gap;

    let mut covers: Vec<(Option<std::path::PathBuf>, String)> = tracks
        .iter()
        .take(4)
        .map(|t| (t.artwork_path.clone(), t.album.clone()))
        .collect();
    while covers.len() < 4 {
        let idx = covers.len();
        covers.push((None, format!("{seed_name}-{idx}")));
    }

    div()
        .w(px(exact))
        .h(px(exact))
        .flex_shrink_0()
        .rounded(px(Radii::CARD))
        .overflow_hidden()
        .flex()
        .flex_col()
        .gap(px(gap))
        .child(
            div()
                .flex()
                .gap(px(gap))
                .child(artwork_box(
                    covers[0].0.as_ref(),
                    &covers[0].1,
                    tile,
                    8.0,
                    palette,
                ))
                .child(artwork_box(
                    covers[1].0.as_ref(),
                    &covers[1].1,
                    tile,
                    8.0,
                    palette,
                )),
        )
        .child(
            div()
                .flex()
                .gap(px(gap))
                .child(artwork_box(
                    covers[2].0.as_ref(),
                    &covers[2].1,
                    tile,
                    8.0,
                    palette,
                ))
                .child(artwork_box(
                    covers[3].0.as_ref(),
                    &covers[3].1,
                    tile,
                    8.0,
                    palette,
                )),
        )
}

pub fn render_playlists_view(
    app: &SonydyApp,
    layout: LayoutMode,
    content_width_px: f32,
    palette: &ThemePalette,
    cx: &mut Context<SonydyApp>,
) -> impl IntoElement {
    let scale = app.font_scale();
    let is_mobile = layout == LayoutMode::Mobile;
    let max_w = if layout.is_wide() { 1240.0 } else { 1020.0 };
    let avail_w = content_width_px.min(max_w).max(280.0);
    let gap = if is_mobile { 12.0 } else { 16.0 };
    let min_card_w = if is_mobile { 154.0 } else { 205.0 };
    let cols = (((avail_w + gap) / (min_card_w + gap)).floor() as usize).clamp(2, 5);
    let card_w = ((avail_w - gap * (cols as f32 - 1.0)) / cols as f32)
        .floor()
        .max(140.0);
    let mosaic_sz = (card_w - 26.0).max(108.0);
    let accent = palette.accent;
    let accent_contrast = palette.accent_contrast;

    let mut grid = div().flex().flex_wrap().gap(px(gap));

    for pl in &app.playlists {
        let pl_id = pl.id;
        let pl_name = pl.name.clone();
        let tracks: Vec<_> = pl
            .track_ids
            .iter()
            .filter_map(|&id| app.track_by_id(id))
            .collect();
        let total_secs: f64 = tracks.iter().map(|t| t.duration_secs).sum();
        let first_id = tracks.first().map(|t| t.id);
        let queue = pl.track_ids.clone();
        let hover_border = palette.border_hover;

        let collage = div()
            .relative()
            .child(playlist_mosaic(&tracks, &pl.name, mosaic_sz, palette))
            .when_some(first_id, |d, tid| {
                let ctx_label = crate::tf!("Depuis « {pl_name} »", "From “{pl_name}”");
                d.child(
                    div()
                        .id(("pl-card-play", pl_id as usize))
                        .group("pl-qp")
                        .absolute()
                        .bottom(px(8.0))
                        .right(px(8.0))
                        .size(px(34.0))
                        .rounded(px(Radii::PILL))
                        .bg(palette.surface_elevated)
                        .border_1()
                        .border_color(palette.border_strong)
                        .opacity(0.0)
                        .group_hover("pl-card", |s| s.opacity(1.0))
                        .flex()
                        .items_center()
                        .justify_center()
                        .cursor_pointer()
                        .hover(move |s| s.bg(accent).border_color(accent))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            cx.stop_propagation();
                            this.play_track_with_context(
                                tid,
                                Some(queue.clone()),
                                ctx_label.clone(),
                            );
                            cx.notify();
                        }))
                        .child(
                            icon_svg("icons/play.svg", 14.5, palette.text_primary)
                                .group_hover("pl-qp", move |s| s.text_color(accent_contrast)),
                        ),
                )
            });

        let mut card = div()
            .id(("pl-card", pl_id as usize))
            .group("pl-card")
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

        grid = grid.child(
            card.child(collage)
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(2.0))
                        .child(
                            div()
                                .text_size(px(14.5 * scale))
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .text_color(palette.text_primary)
                                .child(ellipsized_line(&pl.name, 14.5 * scale, palette)),
                        )
                        .child(
                            div()
                                .text_size(px(12.2 * scale))
                                .text_color(palette.text_secondary)
                                .child(ellipsized_line(
                                    if pl.description.is_empty() {
                                        crate::i18n::tr("Playlist personnelle", "Personal playlist")
                                    } else {
                                        &pl.description
                                    },
                                    12.2 * scale,
                                    palette,
                                )),
                        ),
                )
                .child(
                    div()
                        .text_size(px(11.6))
                        .text_color(palette.text_muted)
                        .child(crate::tf!("{} titres · {}", "{} tracks · {}",
                            tracks.len(),
                            format_total_minutes(total_secs)
                        )),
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
                                        .text_size(
                                            px((if is_mobile { 22.0 } else { 25.0 }) * scale),
                                        )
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
                                .text_size(px(13.2 * scale))
                                .text_color(palette.text_secondary)
                                .child(crate::tf!("{} playlists personnelles", "{} personal playlists", app.playlists.len())),
                        ),
                )
                .child(
                    primary_button(
                        "pl-create-btn",
                        Some("icons/plus.svg"),
                        crate::i18n::tr("Nouvelle playlist", "New playlist"),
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
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(palette.text_primary)
                        .child(crate::i18n::tr("Créez votre première playlist", "Create your first playlist")),
                )
                .child(
                    div()
                        .text_size(px(13.2))
                        .text_color(palette.text_secondary)
                        .child(crate::i18n::tr("Rassemblez vos morceaux par humeur ou moment d'écoute.", "Group tracks by mood or occasion.")),
                )
                .into_any_element()
        } else {
            grid.into_any_element()
        })
}

/// Playlist detail view, matching the album hero card (2×2 mosaic + Play + Shuffle
/// + Edit and a confirmed Delete).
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
        .filter_map(|&id| app.track_by_id(id))
        .collect();
    let total_secs: f64 = tracks.iter().map(|t| t.duration_secs).sum();
    let first_id = tracks.first().map(|t| t.id);
    let queue_play = pl.track_ids.clone();
    let queue_shuffle = pl.track_ids.clone();
    let queue_list = pl.track_ids.clone();
    let ctx_label = crate::tf!("Depuis « {} »", "From “{}”", pl.name);
    let art_w = (app.table_width.get() - 8.).clamp(230., 520.);
    let art_h = art_w * 0.45;
    let tint = tracks
        .iter()
        .find_map(|t| t.ambient_rgb)
        .unwrap_or(palette.accent_rgb);
    let [r, g, b] = crate::theme::tokens::mix_rgb(
        palette.surface_rgb,
        tint,
        if palette.is_dark { 0.42 } else { 0.28 },
    );
    let surface = palette.surface;
    let backdrop = gpui::linear_gradient(
        180.,
        gpui::linear_color_stop(crate::theme::rgba_u8(r, g, b, 1.), 0.),
        gpui::linear_color_stop(surface, 1.),
    );

    div()
        .flex()
        .flex_col()
        .gap(px(20.0))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .flex_wrap()
                .gap(px(8.0))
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
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .child(
                            glass_button(
                                "pl-detail-edit",
                                Some("icons/edit.svg"),
                                crate::i18n::tr("Modifier", "Edit"),
                                palette,
                            )
                            .on_click(cx.listener(
                                move |this, _, _, cx| {
                                    cx.stop_propagation();
                                    this.open_edit_playlist_modal(playlist_id);
                                    cx.notify();
                                },
                            )),
                        )
                        .child(
                            danger_ghost_button(
                                "pl-detail-delete",
                                Some("icons/trash.svg"),
                                crate::i18n::tr("Supprimer", "Delete"),
                                palette,
                            )
                            .on_click(cx.listener(
                                move |this, _, _, cx| {
                                    cx.stop_propagation();
                                    this.open_delete_playlist_confirm(playlist_id);
                                    cx.notify();
                                },
                            )),
                        ),
                ),
        )
        .child(
            glass_card(palette)
                .w_full()
                .rounded(px(18.))
                .border_color(palette.border_strong)
                .border_b(px(0.5))
                .border_r(px(0.5))
                .overflow_hidden()
                .flex()
                .flex_col()
                .items_center()
                .when(!tracks.is_empty(), |d| {
                    d.child(
                        div()
                            .relative()
                            .w_full()
                            .h(px(art_h))
                            .rounded_t(px(17.))
                            .bg(backdrop)
                            .flex()
                            .justify_center()
                            .items_center()
                            .when_some(app.playlist_art.image.clone(), |d, image| {
                                d.child(
                                    gpui::img(image)
                                        .w(px(art_w))
                                        .h(px(art_h))
                                        .object_fit(gpui::ObjectFit::Fill),
                                )
                            })
                            .when(app.playlist_art.image.is_none(), |d| {
                                d.child(playlist_mosaic(&tracks, &pl.name, art_h * 0.85, palette))
                            })
                            .child(
                                div()
                                    .absolute()
                                    .bottom_0()
                                    .left_0()
                                    .right_0()
                                    .h(px(art_h * 0.60))
                                    .bg(gpui::linear_gradient(
                                        180.,
                                        gpui::linear_color_stop(surface.opacity(0.), 0.),
                                        gpui::linear_color_stop(surface, 1.),
                                    )),
                            ),
                    )
                })
                .child(
                    div()
                        .relative()
                        .px(px(14.))
                        .pb(px(18.))
                        .mt(px(if tracks.is_empty() {
                            18.
                        } else {
                            -art_h * 0.21
                        }))
                        .min_w_0()
                        .w_full()
                        .flex()
                        .flex_col()
                        .items_center()
                        .gap(px(5.))
                        .child(
                            div()
                                .w_full()
                                .text_center()
                                .text_size(px((if is_mobile { 24.0 } else { 31.0 }) * scale))
                                .font_weight(gpui::FontWeight::EXTRA_BOLD)
                                .text_color(palette.text_primary)
                                .child(pl.name.clone()),
                        )
                        .when(!pl.description.is_empty(), |d| {
                            d.child(
                                div()
                                    .text_size(px(13.2 * scale))
                                    .text_color(palette.text_secondary)
                                    .text_center()
                                    .child(pl.description.clone()),
                            )
                        })
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(7.0))
                                .text_size(px(12.6))
                                .text_color(palette.text_muted)
                                .child(crate::i18n::tracks(tracks.len()))
                                .child("·")
                                .child(format_total_minutes(total_secs)),
                        )
                        .when_some(first_id, |d, tid| {
                            d.child(
                                div()
                                    .pt(px(8.0))
                                    .flex()
                                    .items_center()
                                    .flex_wrap()
                                    .justify_center()
                                    .gap(px(8.0))
                                    .child(
                                        primary_button(
                                            "pl-detail-play",
                                            Some("icons/play.svg"),
                                            crate::i18n::tr("Lire", "Play"),
                                            palette,
                                        )
                                        .on_click(
                                            cx.listener(move |this, _, _, cx| {
                                                cx.stop_propagation();
                                                this.play_track_with_context(
                                                    tid,
                                                    Some(queue_play.clone()),
                                                    ctx_label.clone(),
                                                );
                                                cx.notify();
                                            }),
                                        ),
                                    )
                                    .child(
                                        tinted_button(
                                            "pl-detail-shuffle",
                                            Some("icons/shuffle.svg"),
                                            crate::i18n::tr("Aléatoire", "Shuffle"),
                                            palette,
                                        )
                                        .on_click(
                                            cx.listener(move |this, _, _, cx| {
                                                cx.stop_propagation();
                                                this.start_shuffled_playback(queue_shuffle.clone());
                                                cx.notify();
                                            }),
                                        ),
                                    ),
                            )
                        }),
                ),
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
