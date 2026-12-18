use crate::app::{ActiveView, SonydyApp};
use crate::models::Album;
use crate::theme::{rgba_u8, Radii, ThemePalette};
use crate::ui::components::artwork::artwork_box;
use crate::ui::components::button::{eq_bars, icon_svg};
use crate::ui::components::track_row::ellipsized_line;
use gpui::{Animation, AnimationExt, ease_out_quint, div, prelude::*, px, Context, IntoElement};

pub fn render_album_card(
    album: &Album,
    index: usize,
    card_w: f32,
    is_current_album: bool,
    hovering: bool,
    leaving: bool,
    is_playing: bool,
    palette: &ThemePalette,
    scale: f32,
    cx: &mut Context<SonydyApp>,
) -> impl IntoElement {
    let title_key = album.key.clone();
    let artist_name = album.artist.clone();
    let album_key = album.key.clone();
    let album_title = album.title.clone();
    let album_tracks = album.track_ids.clone();
    let first_track = album.track_ids.first().copied();
    let subtitle = match album.year {
        Some(y) => format!("{} · {y}", crate::i18n::artist(&album.artist)),
        None => crate::i18n::artist(&album.artist).to_owned(),
    };
    let accent = palette.accent;
    let accent_contrast = palette.accent_contrast;

    // The cover hides part of the record that slides out on hover.
    let art_sz = (card_w * 0.84).floor();
    let disc = art_sz * 0.94;
    let ink = rgba_u8(26, 24, 31, 1.0);
    let groove = rgba_u8(255, 255, 255, 0.13);
    let card = div()
        .id(("album-card", index))
        .group("album-card")
        .on_hover(cx.listener(move |this, inside: &bool, _, cx| {
            if *inside {
                this.disc_leaving = this
                    .disc_hover
                    .or(this.disc_leaving.filter(|i| *i != index));
                this.disc_hover = Some(index);
            } else if this.disc_hover == Some(index) {
                this.disc_leaving = Some(index);
                this.disc_hover = None;
            }
            cx.notify();
        }))
        .w(px(card_w))
        .flex_shrink_0()
        .flex()
        .flex_col()
        .gap(px(9.0))
        .cursor_pointer()
        .on_click(cx.listener(move |this, _, _, cx| {
            cx.stop_propagation();
            this.navigate(ActiveView::AlbumDetail(album_key.clone()));
            cx.notify();
        }));

    card.child(
        div()
            .relative()
            .w_full()
            .h(px(art_sz))
            .child(
                div()
                    .absolute()
                    .right(px(if is_current_album { 0. } else { card_w * 0.075 }))
                    .top(px((art_sz - disc) / 2.0))
                    .size(px(disc))
                    .rounded_full()
                    .bg(ink)
                    .flex()
                    .items_center()
                    .justify_center()
                    .children([0.94, 0.87, 0.80, 0.67, 0.60].map(|ratio| {
                        let inset = disc * (1.0 - ratio) / 2.0;
                        div()
                            .absolute()
                            .left(px(inset))
                            .top(px(inset))
                            .size(px(disc * ratio))
                            .rounded_full()
                            .border_1()
                            .border_color(groove)
                    }))
                    .child(div().size(px(disc * 0.36)).rounded_full().bg(accent))
                    .map(|vinyl| {
                        if !is_current_album && (hovering || leaving) {
                            vinyl
                                .with_animation(
                                    (if hovering { "vinyl-in" } else { "vinyl-out" }, index),
                                    Animation::new(std::time::Duration::from_millis(240))
                                        .with_easing(ease_out_quint()),
                                    move |d, t| {
                                        d.right(px(card_w
                                            * 0.075
                                            * if hovering { 1. - t } else { t }))
                                    },
                                )
                                .into_any_element()
                        } else {
                            vinyl.into_any_element()
                        }
                    }),
            )
            .child(
                div()
                    .relative()
                    .size(px(art_sz))
                    .child(artwork_box(
                        album.artwork_path.as_ref(),
                        &album.title,
                        art_sz,
                        Radii::CONTROL,
                        palette,
                    ))
                    // Subtle equalizer pill on the album now playing
                    .when(is_current_album, |d| {
                        d.child(
                            div()
                                .absolute()
                                .top(px(8.0))
                                .left(px(8.0))
                                .px(px(7.0))
                                .py(px(4.5))
                                .rounded(px(Radii::PILL))
                                .bg(rgba_u8(16, 14, 18, 0.72))
                                .border_1()
                                .border_color(rgba_u8(255, 255, 255, 0.16))
                                .child(eq_bars(
                                    ("alb-eq", index),
                                    is_playing,
                                    rgba_u8(255, 252, 247, 1.0),
                                )),
                        )
                    })
                    // Clean cover at rest: the Play button appears only on card hover
                    .when_some(first_track, |d, tid| {
                        let ctx_label = crate::tf!("Depuis « {album_title} »", "From “{album_title}”");
                        d.child(
                            div()
                                .id(("album-quick-play", index))
                                .group("alb-qp")
                                .absolute()
                                .bottom(px(8.0))
                                .right(px(8.0))
                                .size(px(34.0))
                                .rounded(px(Radii::PILL))
                                .bg(palette.surface_elevated)
                                .border_1()
                                .border_color(palette.border_strong)
                                .opacity(0.0)
                                .group_hover("album-card", |s| s.opacity(1.0))
                                .flex()
                                .items_center()
                                .justify_center()
                                .cursor_pointer()
                                .hover(move |s| s.bg(accent).border_color(accent))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    cx.stop_propagation();
                                    this.play_track_with_context(
                                        tid,
                                        Some(album_tracks.clone()),
                                        ctx_label.clone(),
                                    );
                                    cx.notify();
                                }))
                                .child(
                                    icon_svg("icons/play.svg", 14.5, palette.text_primary)
                                        .group_hover("alb-qp", move |s| {
                                            s.text_color(accent_contrast)
                                        }),
                                ),
                        )
                    }),
            ),
    )
    .child(
        div()
            .flex()
            .flex_col()
            .gap(px(2.0))
            .child(
                div()
                    .text_size(px(13.6 * scale))
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .text_color(if is_current_album {
                        palette.accent
                    } else {
                        palette.text_primary
                    })
                    .id(("album-name", index))
                    .hover(move |s| s.text_color(accent))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        cx.stop_propagation();
                        this.album_sheet(&title_key);
                        cx.notify();
                    }))
                    .child(ellipsized_line(
                        crate::i18n::album(&album.title),
                        13.6 * scale,
                        palette,
                    )),
            )
            .child(
                div()
                    .text_size(px(12.0 * scale))
                    .text_color(palette.text_secondary)
                    .id(("album-artist", index))
                    .hover(move |s| s.text_color(accent))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        cx.stop_propagation();
                        this.artist_sheet(&artist_name);
                        cx.notify();
                    }))
                    .child(ellipsized_line(&subtitle, 12.0 * scale, palette)),
            ),
    )
}
