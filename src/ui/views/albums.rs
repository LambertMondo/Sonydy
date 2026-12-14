use crate::app::{ActiveView, SonydyApp};
use crate::theme::{PageFamily, Radii, ThemePalette};
use crate::ui::components::album_card::render_album_card;
use crate::ui::components::artwork::artwork_box;
use crate::ui::components::button::{glass_button, icon_svg, primary_button};
use crate::ui::components::glass_panel::{family_badge, format_badge, glass_card};
use crate::ui::components::track_row::{render_track_list, TrackRowOptions};
use crate::ui::layout::LayoutMode;
use gpui::{
    div, ease_out_quint, prelude::*, px, uniform_list, Animation, AnimationExt, Context,
    IntoElement,
};
use std::rc::Rc;
use std::time::Duration;

/// Grille d'albums virtualisée (`uniform_list` par rangée de cartes) :
/// même avec 500+ albums, seules les ~4 rangées visibles sont rendues en mémoire.
pub fn render_albums_view(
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
    let min_card_w = if is_mobile { 148.0 } else { 168.0 };
    let cols = (((avail_w + gap) / (min_card_w + gap)).floor() as usize).clamp(2, 5);
    // Largeur fluide exacte : les `cols` cartes remplissent 100 % de la ligne sans bande vide à droite.
    let card_w = ((avail_w - gap * (cols as f32 - 1.0)) / cols as f32)
        .floor()
        .max(120.0);
    let total_albums = app.albums.len();
    let row_count = total_albums.div_ceil(cols);
    let palette_copy = palette.clone();

    div()
        .flex_1()
        .min_h_0()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(18.0))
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
                        .text_size(px(13.2 * scale))
                        .text_color(palette.text_secondary)
                        .child("Pochettes extraites et recadrées automatiquement"),
                ),
        )
        .child(if app.albums.is_empty() {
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
                        .child("Aucun album indexé pour le moment."),
                )
                .into_any_element()
        } else {
            // +1 rangée tampon transparente en fin de grille pour dégager la dernière ligne d'albums
            // au-dessus du dock lecteur et de la barre mobile flottante.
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
                        let end = (start + cols).min(this.albums.len());
                        let mut row = div()
                            .w_full()
                            .pb(px(gap))
                            .flex()
                            .flex_row()
                            .gap(px(gap));
                        for idx in start..end {
                            let alb = this.albums[idx].clone();
                            row = row.child(render_album_card(
                                &alb,
                                idx,
                                card_w,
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
        .filter_map(|&id| app.track_by_id(id).cloned())
        .collect();
    let first_id = tracks.first().map(|t| t.id);
    let queue = album.track_ids.clone();
    let queue_list = Rc::new(album.track_ids.clone());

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
                    "Tous les albums",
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
                    if is_mobile { 164.0 } else { 188.0 },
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
                                .max_w_full()
                                .text_size(px((if is_mobile { 20.0 } else { 24.0 }) * scale))
                                .font_weight(gpui::FontWeight::EXTRA_BOLD)
                                .text_color(palette.text_primary)
                                .truncate()
                                .child(album.title.clone()),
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
                                        .child(album.artist.clone()),
                                )
                                .child("·")
                                .child(format!("{} morceaux", album.track_count))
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
                                    .gap(px(8.0))
                                    .child(
                                        primary_button(
                                            "album-play-all",
                                            Some("icons/play.svg"),
                                            "Lire l'album",
                                            palette,
                                        )
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            cx.stop_propagation();
                                            this.play_track(tid, Some(queue.clone()));
                                            cx.notify();
                                        })),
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
                        .text_size(px(16.0 * scale))
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(palette.text_primary)
                        .child("Pistes de l'album"),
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
