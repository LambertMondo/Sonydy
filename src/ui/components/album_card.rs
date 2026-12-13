use crate::app::{ActiveView, SonydyApp};
use crate::models::Album;
use crate::theme::ThemePalette;
use crate::ui::components::artwork::artwork_box;
use crate::ui::components::button::icon_svg;
use crate::ui::layout::LayoutMode;
use gpui::{div, point, prelude::*, px, BoxShadow, Context, IntoElement};

pub fn render_album_card(
    album: &Album,
    index: usize,
    layout: LayoutMode,
    palette: &ThemePalette,
    scale: f32,
    cx: &mut Context<SonydyApp>,
) -> impl IntoElement {
    let album_key = album.key.clone();
    let album_tracks = album.track_ids.clone();
    let first_track = album.track_ids.first().copied();
    let subtitle = match album.year {
        Some(y) => format!("{} · {y}", album.artist),
        None => album.artist.clone(),
    };
    let hover_bg = palette.surface_elevated;
    let border_strong = palette.border_strong;
    let accent = palette.accent;
    let accent_contrast = palette.accent_contrast;

    let (card_w, art_sz) = match layout {
        LayoutMode::Mobile => (156.0, 134.0),
        _ => (184.0, 160.0),
    };

    div()
        .id(("album-card", index))
        .w(px(card_w))
        .p(px(11.0))
        .rounded(px(18.0))
        .bg(palette.surface)
        .border_1()
        .border_color(palette.border)
        .shadow(vec![BoxShadow {
            color: palette.shadow_color,
            offset: point(px(0.0), px(8.0)),
            blur_radius: px(20.0),
            spread_radius: px(0.0),
        }])
        .flex()
        .flex_col()
        .gap(px(10.0))
        .cursor_pointer()
        .hover(move |s| s.bg(hover_bg).border_color(border_strong))
        .on_click(cx.listener(move |this, _, _, cx| {
            cx.stop_propagation();
            this.navigate(ActiveView::AlbumDetail(album_key.clone()));
            cx.notify();
        }))
        .child(
            div()
                .relative()
                .size(px(art_sz))
                .child(artwork_box(
                    album.artwork_path.as_ref(),
                    &album.title,
                    art_sz,
                    14.0,
                    palette,
                ))
                .when_some(first_track, |d, tid| {
                    d.child(
                        div()
                            .id(("album-quick-play", index))
                            .absolute()
                            .bottom(px(8.0))
                            .right(px(8.0))
                            .size(px(34.0))
                            .rounded(px(999.0))
                            .bg(palette.surface_elevated)
                            .border_1()
                            .border_color(palette.border_strong)
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor_pointer()
                            .hover(move |s| s.bg(accent).text_color(accent_contrast))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                cx.stop_propagation();
                                this.play_track(tid, Some(album_tracks.clone()));
                                cx.notify();
                            }))
                            .child(icon_svg("icons/play.svg", 14.5, palette.text_primary)),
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
                        .text_color(palette.text_primary)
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
