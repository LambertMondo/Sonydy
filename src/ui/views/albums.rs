use crate::app::{ActiveView, AlbumSort, SonydyApp};
use crate::models::track::format_total_minutes;
use crate::theme::{PageFamily, Radii, ThemePalette};
use crate::ui::components::album_card::render_album_card;
use crate::ui::components::artwork::artwork_box;
use crate::ui::components::button::{glass_button, icon_svg, primary_button, tinted_button};
use crate::ui::components::glass_panel::{family_badge, format_badge, glass_card};
use crate::ui::components::track_row::{render_track_list, title_line, TrackRowOptions};
use crate::ui::layout::LayoutMode;
use gpui::{
    div, ease_out_quint, prelude::*, px, uniform_list, Animation, AnimationExt, Context,
    IntoElement,
};
use std::rc::Rc;
use std::time::Duration;

/// Virtualized album grid (`uniform_list` per row) sorted A–Z / artist / year:
/// even with 500+ albums, only the ~4 visible rows are rendered.
pub fn render_albums_view(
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
    let min_card_w = if is_mobile { 148.0 } else { 168.0 };
    let cols = (((avail_w + gap) / (min_card_w + gap)).floor() as usize).clamp(2, 6);
    let card_w = ((avail_w - gap * (cols as f32 - 1.0)) / cols as f32)
        .floor()
        .max(120.0);

    let sorted = app.sorted_album_indices();
    let total_albums = sorted.len();
    let row_count = total_albums.div_ceil(cols);
    let total_secs: f64 = app.tracks.iter().map(|t| t.duration_secs).sum();
    let current_sort = app.album_sort;
    let current_track_id = app.current_track_id;
    let is_playing = app.playback.is_playing;
    let palette_copy = *palette;

    let mut sort_pills = div().flex().items_center().gap(px(6.0));
    for mode in AlbumSort::ALL {
        let active = current_sort == mode;
        let hover_bg = palette.surface_hover;
        sort_pills = sort_pills.child(
            div()
                .id(("alb-sort", mode as usize))
                .h(px(30.0))
                .px(px(11.0))
                .rounded(px(Radii::PILL))
                .bg(if active {
                    palette.accent_soft
                } else {
                    palette.surface
                })
                .border_1()
                .border_color(if active {
                    palette.accent
                } else {
                    palette.border
                })
                .flex()
                .items_center()
                .text_size(px(12.0))
                .font_weight(if active {
                    gpui::FontWeight::SEMIBOLD
                } else {
                    gpui::FontWeight::MEDIUM
                })
                .text_color(if active {
                    palette.accent
                } else {
                    palette.text_secondary
                })
                .cursor_pointer()
                .when(!active, |d| d.hover(move |s| s.bg(hover_bg)))
                .on_click(cx.listener(move |this, _, _, cx| {
                    cx.stop_propagation();
                    this.album_sort = mode;
                    cx.notify();
                }))
                .child(mode.label()),
        );
    }

    div()
        .flex_1()
        .min_h_0()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(16.0))
        .child(
            div()
                .flex()
                .items_end()
                .justify_between()
                .flex_wrap()
                .gap(px(10.0))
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
                                        .child("Albums"),
                                )
                                .child(family_badge(
                                    format!("{total_albums}"),
                                    PageFamily::Albums,
                                    palette,
                                )),
                        )
                        .child(
                            div()
                                .text_size(px(13.0 * scale))
                                .text_color(palette.text_secondary)
                                .child(format!("{} · {} · {}",
                                    crate::i18n::albums(total_albums), crate::i18n::tracks(app.tracks.len()),
                                    format_total_minutes(total_secs)
                                )),
                        ),
                )
                .when(total_albums > 1, |d| {
                    d.child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .when(!is_mobile, |d| {
                                d.child(
                                    div()
                                        .text_size(px(12.0))
                                        .text_color(palette.text_muted)
                                        .child(crate::i18n::tr("Tri :", "Sort by")),
                                )
                            })
                            .child(sort_pills),
                    )
                }),
        )
        .child(if sorted.is_empty() {
            glass_card(palette)
                .p(px(36.0))
                .flex()
                .flex_col()
                .items_center()
                .gap(px(10.0))
                .child(icon_svg("icons/albums.svg", 32.0, palette.text_muted))
                .child(
                    div()
                        .text_size(px(14.5))
                        .text_color(palette.text_secondary)
                        .child(crate::i18n::tr("Aucun album indexé pour le moment.", "No albums yet.")),
                )
                .into_any_element()
        } else {
            let sorted_grid = sorted.clone();
            uniform_list(
                "albums-virtual-grid",
                row_count + 1,
                cx.processor(move |this, range: std::ops::Range<usize>, _window, cx| {
                    let mut rows = Vec::with_capacity(range.len());
                    for row_idx in range {
                        if row_idx >= row_count {
                            rows.push(div().w_full().h(px(1.0)).into_any_element());
                            continue;
                        }
                        let start = row_idx * cols;
                        let end = (start + cols).min(sorted_grid.len());
                        let mut row = div().w_full().pb(px(gap)).flex().flex_row().gap(px(gap));
                        for idx in start..end {
                            let Some(alb) = this.albums.get(sorted_grid[idx]) else {
                                continue;
                            };
                            let is_cur =
                                current_track_id.is_some_and(|cid| alb.track_ids.contains(&cid));
                            row = row.child(render_album_card(
                                alb,
                                idx,
                                card_w,
                                is_cur,
                                this.disc_hover == Some(idx),
                                this.disc_leaving == Some(idx),
                                is_playing,
                                &palette_copy,
                                scale,
                                cx,
                            ));
                        }
                        rows.push(
                            row.with_animation(
                                ("album-row-reveal", row_idx),
                                Animation::new(Duration::from_millis(180))
                                    .with_easing(ease_out_quint()),
                                |el, t| el.opacity(t),
                            )
                            .into_any_element(),
                        );
                    }
                    rows
                }),
            )
            .flex_1()
            .min_h_0()
            .w_full()
            .into_any_element()
        })
}

pub fn render_album_detail_view(
    app: &SonydyApp,
    album_key: &str,
    layout: LayoutMode,
    palette: &ThemePalette,
    cx: &mut Context<SonydyApp>,
) -> impl IntoElement {
    let scale = app.font_scale();
    let is_mobile = layout == LayoutMode::Mobile;
    let Some(album) = app.albums.iter().find(|a| a.key == album_key).cloned() else {
        return render_albums_view(app, layout, 960.0, palette, cx).into_any_element();
    };

    let tracks: Vec<_> = album
        .track_ids
        .iter()
        .filter_map(|&id| app.track_by_id(id))
        .collect();
    let first_id = tracks.first().map(|t| t.id);
    let queue_play = album.track_ids.clone();
    let queue_shuffle = album.track_ids.clone();
    let queue_list = Rc::new(album.track_ids.clone());
    let title_key = album.key.clone();
    let artist_name = album.artist.clone();
    let link_color = palette.accent;
    let ctx_label = crate::tf!("Depuis « {} »", "From “{}”", album.title);

    let eyebrow = match (&album.genre, album.year) {
        (Some(g), Some(y)) => format!("{} · {y}", g.to_uppercase()),
        (Some(g), None) => g.to_uppercase(),
        (None, Some(y)) => format!("ALBUM · {y}"),
        (None, None) => "ALBUM".to_string(),
    };

    div()
        .flex()
        .flex_col()
        .gap(px(20.0))
        .child(
            div().flex().child(
                glass_button(
                    "album-back",
                    Some("icons/chevron-left.svg"),
                    crate::i18n::tr("Tous les albums", "All albums"),
                    palette,
                )
                .on_click(cx.listener(|this, _, _, cx| {
                    cx.stop_propagation();
                    this.navigate(ActiveView::Albums);
                    cx.notify();
                })),
            ),
        )
        .child(
            glass_card(palette)
                .p(px(if is_mobile { 18.0 } else { 22.0 }))
                .flex()
                .when(is_mobile, |d| d.flex_col().items_center())
                .when(!is_mobile, |d| d.flex_row().items_end())
                .gap(px(if is_mobile { 16.0 } else { 24.0 }))
                .child(artwork_box(
                    album.artwork_path.as_ref(),
                    &album.title,
                    if is_mobile { 164.0 } else { 180.0 },
                    Radii::CARD,
                    palette,
                ))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .w_full()
                        .flex()
                        .flex_col()
                        .when(is_mobile, |d| d.items_center())
                        .gap(px(7.0))
                        .child(
                            div()
                                .text_size(px(11.0))
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .text_color(palette.accent)
                                .child(eyebrow),
                        )
                        .child(
                            div()
                                .w_full()
                                .text_size(px((if is_mobile { 20.0 } else { 24.0 }) * scale))
                                .font_weight(gpui::FontWeight::EXTRA_BOLD)
                                .text_color(palette.text_primary)
                                .id("album-sheet")
                                .cursor_pointer()
                                .hover(move |s| s.text_color(link_color))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.album_sheet(&title_key);
                                    cx.notify();
                                }))
                                .child(title_line(
                                    crate::i18n::album(&album.title),
                                    (if is_mobile { 20.0 } else { 24.0 }) * scale,
                                    palette,
                                    is_mobile,
                                )),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .flex_wrap()
                                .when(is_mobile, |d| d.justify_center())
                                .gap(px(7.0))
                                .text_size(px(13.5 * scale))
                                .text_color(palette.text_secondary)
                                .child(
                                    div()
                                        .font_weight(gpui::FontWeight::SEMIBOLD)
                                        .text_color(palette.text_primary)
                                        .id("artist-sheet")
                                        .cursor_pointer()
                                        .hover(move |s| s.text_color(link_color))
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.artist_sheet(&artist_name);
                                            cx.notify();
                                        }))
                                        .child(crate::i18n::artist(&album.artist).to_owned()),
                                )
                                .child("·")
                                .child(crate::i18n::tracks(album.track_count))
                                .child("·")
                                .child(album.duration_label())
                                .when(app.settings.show_format_badges, |d| {
                                    d.child(format_badge(album.format_summary.clone(), palette))
                                }),
                        )
                        .when_some(first_id, |d, tid| {
                            d.child(
                                div()
                                    .pt(px(8.0))
                                    .flex()
                                    .items_center()
                                    .flex_wrap()
                                    .when(is_mobile, |d| d.justify_center())
                                    .gap(px(8.0))
                                    .child(
                                        primary_button(
                                            "album-play-all",
                                            Some("icons/play.svg"),
                                            crate::i18n::tr("Lire l'album", "Play album"),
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
                                            "album-shuffle",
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
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(10.0))
                .child(
                    div()
                        .text_size(px(15.5 * scale))
                        .font_weight(gpui::FontWeight::BOLD)
                        .text_color(palette.text_primary)
                        .child(crate::i18n::tr("Pistes de l'album", "Album tracks")),
                )
                .child(render_track_list(
                    app,
                    &tracks,
                    TrackRowOptions {
                        show_rank: false,
                        playlist_id: None,
                        context_queue: queue_list,
                    },
                    layout,
                    palette,
                    cx,
                )),
        )
        .into_any_element()
}
