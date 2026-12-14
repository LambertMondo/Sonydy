use crate::app::SonydyApp;
use crate::models::{ListDensity, Track};
use crate::theme::{Radii, ThemePalette};
use crate::ui::components::artwork::artwork_box;
use crate::ui::components::button::{icon_button, icon_svg};
use crate::ui::components::glass_panel::{format_badge, glass_card};
use crate::ui::layout::LayoutMode;
use gpui::{
    div, ease_out_quint, prelude::*, px, uniform_list, Animation, AnimationExt, Context, ElementId,
    IntoElement,
};
use std::rc::Rc;
use std::time::Duration;

#[derive(Clone)]
pub struct TrackRowOptions {
    pub show_rank: bool,
    pub playlist_id: Option<i64>,
    pub context_queue: Rc<Vec<i64>>,
}

/// Rend une ligne unique de piste (partagée entre listes courtes et `uniform_list` virtualisées).
pub fn render_single_track_row(
    app: &SonydyApp,
    track: &Track,
    idx: usize,
    opts: &TrackRowOptions,
    layout: LayoutMode,
    palette: &ThemePalette,
    cx: &mut Context<SonydyApp>,
) -> impl IntoElement {
    let is_mobile = layout == LayoutMode::Mobile;
    let row_py = match app.settings.density {
        ListDensity::Airy => {
            if is_mobile {
                7.5
            } else {
                9.0
            }
        }
        ListDensity::Compact => 5.5,
    };
    let show_formats = app.settings.show_format_badges && !is_mobile;
    let scale = app.font_scale();

    let track_id = track.id;
    let is_current = app.current_track_id == Some(track_id);
    let is_playing_this = is_current && app.playback.is_playing;
    let queue_for_play = Rc::clone(&opts.context_queue);
    let hover_bg = palette.surface_hover;

    let rank_el = if is_current {
        icon_svg(
            if is_playing_this {
                "icons/pause.svg"
            } else {
                "icons/play.svg"
            },
            14.0,
            palette.accent,
        )
        .into_any_element()
    } else {
        div()
            .text_size(px(12.2 * scale))
            .text_color(palette.text_muted)
            .child(format!("{}", idx + 1))
            .into_any_element()
    };

    let mut row = div()
        .id(("track-row", track_id as usize + idx * 100_003))
        .w_full()
        .px(px(if is_mobile { 6.0 } else { 10.0 }))
        .py(px(row_py))
        .rounded(px(Radii::CONTROL))
        .flex()
        .items_center()
        .gap(px(if is_mobile { 8.0 } else { 12.0 }))
        .when(is_current, |d| d.bg(palette.accent_soft))
        .hover(move |s| s.bg(hover_bg))
        // Zone principale cliquable
        .child(
            div()
                .id(("track-play", track_id as usize + idx * 100_007))
                .flex_1()
                .min_w_0()
                .flex()
                .items_center()
                .gap(px(if is_mobile { 9.0 } else { 12.0 }))
                .cursor_pointer()
                .on_click(cx.listener(move |this, _, _, cx| {
                    cx.stop_propagation();
                    if this.current_track_id == Some(track_id)
                        && this.playback.track_id == Some(track_id)
                    {
                        this.toggle_play();
                    } else {
                        this.play_track(track_id, Some((*queue_for_play).clone()));
                    }
                    cx.notify();
                }))
                .when(!is_mobile, |d| {
                    d.child(
                        div()
                            .w(px(24.0))
                            .flex()
                            .items_center()
                            .justify_center()
                            .flex_shrink_0()
                            .child(rank_el),
                    )
                })
                .child(artwork_box(
                    track.artwork_path.as_ref(),
                    &track.album,
                    if is_mobile { 38.0 } else { 42.0 },
                    Radii::CONTROL,
                    palette,
                ))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap(px(1.5))
                        .child(
                            div()
                                .text_size(px(13.6 * scale))
                                .font_weight(if is_current {
                                    gpui::FontWeight::SEMIBOLD
                                } else {
                                    gpui::FontWeight::MEDIUM
                                })
                                .text_color(if is_current {
                                    palette.accent
                                } else {
                                    palette.text_primary
                                })
                                .truncate()
                                .child(track.title.clone()),
                        )
                        .child(
                            div()
                                .text_size(px(12.0 * scale))
                                .text_color(palette.text_secondary)
                                .truncate()
                                .child(track.artist.clone()),
                        ),
                ),
        );

    if show_formats {
        row = row.child(format_badge(track.format.clone(), palette));
    }

    if !is_mobile && (opts.show_rank || track.play_count > 0) {
        row = row.child(
            div()
                .w(px(50.0))
                .flex()
                .items_center()
                .justify_end()
                .gap(px(4.0))
                .text_size(px(12.0))
                .text_color(palette.text_muted)
                .child(icon_svg("icons/headphones.svg", 12.0, palette.text_muted))
                .child(format!("{}", track.play_count)),
        );
    }

    let fav_icon = if track.is_favorite {
        "icons/heart-filled.svg"
    } else {
        "icons/heart.svg"
    };
    let fav_color = if track.is_favorite {
        palette.heart
    } else {
        palette.text_muted
    };

    let mut actions = div()
        .flex()
        .items_center()
        .gap(px(2.0))
        .flex_shrink_0()
        .child(
            icon_button(
                ("track-fav", track_id as usize + idx * 100_043),
                fav_icon,
                15.0,
                28.0,
                fav_color,
                palette,
            )
            .on_click(cx.listener(move |this, _, _, cx| {
                cx.stop_propagation();
                this.toggle_favorite(track_id);
                cx.notify();
            })),
        );

    if let Some(pl_id) = opts.playlist_id {
        actions = actions.child(
            icon_button(
                ("track-rem-pl", track_id as usize + idx * 100_049),
                "icons/trash.svg",
                14.0,
                28.0,
                palette.text_muted,
                palette,
            )
            .on_click(cx.listener(move |this, _, _, cx| {
                cx.stop_propagation();
                this.remove_track_from_playlist(pl_id, track_id);
                cx.notify();
            })),
        );
    } else {
        actions = actions.child(
            icon_button(
                ("track-add-pl", track_id as usize + idx * 100_057),
                "icons/plus.svg",
                15.0,
                28.0,
                palette.text_muted,
                palette,
            )
            .on_click(cx.listener(move |this, _, _, cx| {
                cx.stop_propagation();
                this.open_add_to_playlist_modal(track_id);
                cx.notify();
            })),
        );
    }

    actions = actions.child(
        div()
            .w(px(if is_mobile { 40.0 } else { 46.0 }))
            .flex_shrink_0()
            .text_size(px(12.0))
            .text_color(palette.text_muted)
            .flex()
            .justify_end()
            .child(track.duration_formatted()),
    );

    row.child(actions)
}

/// Liste courte de pistes (Accueil court, Favoris, détail d'album ou playlist)
/// avec séparateur fin 1 px entre chaque morceau.
pub fn render_track_list(
    app: &SonydyApp,
    tracks: &[Track],
    opts: TrackRowOptions,
    layout: LayoutMode,
    palette: &ThemePalette,
    cx: &mut Context<SonydyApp>,
) -> impl IntoElement {
    if tracks.is_empty() {
        return render_empty_track_card(palette).into_any_element();
    }

    let sep_color = palette.border.opacity(0.65);
    let mut list = glass_card(palette).p(px(6.0)).flex().flex_col();

    for (idx, track) in tracks.iter().enumerate() {
        if idx > 0 {
            list = list.child(
                div()
                    .w_full()
                    .px(px(10.0))
                    .py(px(1.0))
                    .child(div().w_full().h(px(1.0)).bg(sep_color)),
            );
        }
        list = list.child(render_single_track_row(
            app, track, idx, &opts, layout, palette, cx,
        ));
    }

    list.into_any_element()
}

/// Liste virtualisée (`uniform_list`) : ne monte que les ~15 pistes visibles à l'écran,
/// même sur des milliers de résultats (Accueil, Favoris, Recherche).
/// S'étend jusqu'au bord inférieur derrière le dock lecteur / la barre flottante mobile,
/// avec des lignes tampons transparentes en fin de liste pour dégager la dernière piste.
pub fn render_virtualized_track_list(
    id: impl Into<ElementId>,
    track_ids: Rc<Vec<i64>>,
    opts: TrackRowOptions,
    layout: LayoutMode,
    palette: &ThemePalette,
    cx: &mut Context<SonydyApp>,
) -> impl IntoElement {
    if track_ids.is_empty() {
        return render_empty_track_card(palette).into_any_element();
    }

    let is_mobile = layout == LayoutMode::Mobile;
    let trailing_spacers: usize = if is_mobile { 4 } else { 2 };
    let real_len = track_ids.len();
    let count = real_len + trailing_spacers;
    let palette_copy = palette.clone();
    let sep_color = palette.border.opacity(0.65);

    let mut container = div()
        .relative()
        .flex_1()
        .min_h_0()
        .w_full()
        .bg(palette.surface)
        .border_t_1()
        .border_l_1()
        .border_r_1()
        .border_color(palette.border)
        .rounded_t(px(Radii::CARD))
        .px(px(6.0))
        .pt(px(6.0))
        .pb_0()
        .flex()
        .flex_col();

    if !palette.no_shadows {
        container = container.shadow(vec![gpui::BoxShadow {
            color: palette.shadow_color,
            offset: gpui::point(px(0.0), px(2.0)),
            blur_radius: px(10.0),
            spread_radius: px(0.0),
        }]);
    }

    container
        .child(
            uniform_list(
                id,
                count,
                cx.processor(move |this, range: std::ops::Range<usize>, _window, cx| {
                    let mut out = Vec::with_capacity(range.len());
                    for idx in range {
                        if let Some(&tid) = track_ids.get(idx)
                            && let Some(track) = this.track_by_id(tid).cloned()
                        {
                            let show_sep = idx + 1 < real_len;
                            out.push(
                                div()
                                    .w_full()
                                    .flex()
                                    .flex_col()
                                    .child(render_single_track_row(
                                        this,
                                        &track,
                                        idx,
                                        &opts,
                                        layout,
                                        &palette_copy,
                                        cx,
                                    ))
                                    // Séparateur uniforme 1 px entre chaque piste (hauteur identique sur tous les slots)
                                    .child(
                                        div().w_full().px(px(10.0)).py(px(1.0)).child(
                                            div()
                                                .w_full()
                                                .h(px(1.0))
                                                .when(show_sep, |d| d.bg(sep_color)),
                                        ),
                                    )
                                    .with_animation(
                                        ("vtrack-reveal", tid as usize),
                                        Animation::new(Duration::from_millis(160))
                                            .with_easing(ease_out_quint()),
                                        |el, t| el.opacity(t),
                                    )
                                    .into_any_element(),
                            );
                        } else {
                            // Espace tampon transparent en bas de liste (dégagement chrome flottante)
                            out.push(div().w_full().h(px(1.0)).into_any_element());
                        }
                    }
                    out
                }),
            )
            .flex_1()
            .min_h_0()
            .w_full(),
        )
        .into_any_element()
}

fn render_empty_track_card(palette: &ThemePalette) -> impl IntoElement {
    glass_card(palette)
        .p(px(36.0))
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(px(10.0))
        .child(icon_svg("icons/music-note.svg", 32.0, palette.text_muted))
        .child(
            div()
                .text_size(px(14.5))
                .font_weight(gpui::FontWeight::MEDIUM)
                .text_color(palette.text_secondary)
                .child("Aucun morceau dans cette vue"),
        )
}
