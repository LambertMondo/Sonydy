use crate::app::{ActiveView, SonydyApp};
use crate::models::Album;
use crate::theme::{rgba_u8, Radii, ThemePalette};
use crate::ui::components::artwork::artwork_box;
use crate::ui::components::button::{eq_bars, icon_svg};
use gpui::{div, point, prelude::*, px, BoxShadow, Context, IntoElement};

pub fn render_album_card(
    album: &Album,
    index: usize,
    card_w: f32,
    is_current_album: bool,
    is_playing: bool,
    palette: &ThemePalette,
    scale: f32,
    cx: &mut Context<SonydyApp>,
) -> impl IntoElement {
    let album_key = album.key.clone();
    let album_title = album.title.clone();
    let album_tracks = album.track_ids.clone();
    let first_track = album.track_ids.first().copied();
    let subtitle = match album.year {
        Some(y) => format!("{} · {y}", album.artist),
        None => album.artist.clone(),
    };
    let hover_border = palette.border_hover;
    let accent = palette.accent;
    let accent_contrast = palette.accent_contrast;

    let card_pad = if card_w < 170.0 { 9.0 } else { 11.0 };
    let art_sz = (card_w - card_pad * 2.0 - 2.0).max(96.0);

    let mut card = div()
        .id(("album-card", index))
        .group("album-card")
        .w(px(card_w))
        .flex_shrink_0()
        .p(px(card_pad))
        .rounded(px(Radii::CARD))
        .bg(palette.surface)
        .border_1()
        .border_color(if is_current_album {
            palette.tinted_border
        } else {
            palette.border
        })
        .flex()
        .flex_col()
        .gap(px(9.0))
        .cursor_pointer()
        .hover(move |s| s.border_color(hover_border))
        .on_click(cx.listener(move |this, _, _, cx| {
            cx.stop_propagation();
            this.navigate(ActiveView::AlbumDetail(album_key.clone()));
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

    card.child(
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
            // Pastille égaliseur discrète sur l'album actuellement en lecture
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
            // Pochette 100 % pure au repos : le bouton Play se révèle uniquement au survol de la carte
            .when_some(first_track, |d, tid| {
                let ctx_label = format!("Depuis « {album_title} »");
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
                                .group_hover("alb-qp", move |s| s.text_color(accent_contrast)),
                        ),
                )
            }),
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
                    .truncate()
                    .child(album.title.clone()),
            )
            .child(
                div()
                    .text_size(px(12.0 * scale))
                    .text_color(palette.text_secondary)
                    .truncate()
                    .child(subtitle),
            ),
    )
}
