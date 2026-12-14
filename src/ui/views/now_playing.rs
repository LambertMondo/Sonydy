use crate::app::SonydyApp;
use crate::models::track::format_seconds;
use crate::models::RepeatMode;
use crate::theme::{Radii, ThemePalette};
use crate::ui::components::artwork::artwork_box;
use crate::ui::components::button::{glass_button, icon_button, icon_svg, play_circle_button};
use crate::ui::components::glass_panel::format_badge;
use crate::ui::components::slider::interactive_slider;
use crate::ui::layout::LayoutMode;
use gpui::{div, point, prelude::*, px, uniform_list, BoxShadow, Context, IntoElement};
use std::rc::Rc;

/// Vue immersive En cours de lecture (exclusive : aucune vue derrière, zéro clic parasite).
/// Le fond est assuré par `blurred_backdrop_layer` (flou gaussien 100% opaque de la pochette).
pub fn render_now_playing_view(
    app: &SonydyApp,
    layout: LayoutMode,
    bottom_right_rounding: f32,
    palette: &ThemePalette,
    cx: &mut Context<SonydyApp>,
) -> impl IntoElement {
    let is_mobile = layout == LayoutMode::Mobile;
    let show_side_queue = layout == LayoutMode::Desktop;

    let current = app.current_track().cloned();
    let title = current
        .as_ref()
        .map(|t| t.title.clone())
        .unwrap_or_else(|| "Aucun morceau en lecture".to_string());
    let subtitle = current
        .as_ref()
        .map(|t| match t.year {
            Some(y) => format!("{} — {} ({y})", t.artist, t.album),
            None => format!("{} — {}", t.artist, t.album),
        })
        .unwrap_or_else(|| "Choisissez une piste dans votre bibliothèque".to_string());
    let specs = current
        .as_ref()
        .map(|t| t.specs_label())
        .unwrap_or_else(|| "SONYDŸ AUDIO".to_string());
    let is_fav = current.as_ref().is_some_and(|t| t.is_favorite);
    let current_id = current.as_ref().map(|t| t.id);

    let duration = app
        .playback
        .duration_secs
        .max(current.as_ref().map(|t| t.duration_secs).unwrap_or(0.0));
    let position = app.playback.position_secs.min(duration.max(0.0));
    let progress = if duration > 0.05 {
        (position / duration) as f32
    } else {
        0.0
    };

    let repeat_icon = match app.settings.repeat {
        RepeatMode::One => "icons/repeat-one.svg",
        _ => "icons/repeat.svg",
    };
    let repeat_color = if app.settings.repeat == RepeatMode::Off {
        palette.text_secondary
    } else {
        palette.accent
    };
    let shuffle_color = if app.settings.shuffle {
        palette.accent
    } else {
        palette.text_secondary
    };

    let seek_handle = cx.entity().clone();

    let queue_ids: Rc<Vec<i64>> = Rc::new(if app.queue.is_empty() {
        app.tracks.iter().map(|t| t.id).collect()
    } else {
        app.queue.clone()
    });
    let queue_len = queue_ids.len();

    let art_size = match layout {
        LayoutMode::Desktop => 340.0,
        LayoutMode::Tablet => 300.0,
        LayoutMode::Mobile => 248.0,
    };

    let showing_queue_instead = !show_side_queue && app.now_playing_mobile_queue;
    let hover_bg = palette.surface_hover;

    div()
        .id("now-playing-view")
        .relative()
        .flex_1()
        .min_h_0()
        .w_full()
        .flex()
        .flex_row()
        // Scène principale : grande pochette arrondie + bouton cœur en haut à droite + contrôles centrés
        .child(
            div()
                .relative()
                .flex_1()
                .min_w_0()
                .h_full()
                .px(px(if is_mobile { 18.0 } else { 32.0 }))
                .py(px(18.0))
                .flex()
                .flex_col()
                .gap(px(16.0))
                // Barre d'action haute
                .child(
                    div()
                        .w_full()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            glass_button(
                                "np-close-btn",
                                Some("icons/chevron-down.svg"),
                                "Bibliothèque",
                                palette,
                            )
                            .on_click(cx.listener(|this, _, _, cx| {
                                cx.stop_propagation();
                                this.now_playing_open = false;
                                this.now_playing_mobile_queue = false;
                                cx.notify();
                            })),
                        )
                        .when(!show_side_queue, |d| {
                            d.child(
                                glass_button(
                                    "np-toggle-mob-queue",
                                    Some("icons/list.svg"),
                                    if app.now_playing_mobile_queue {
                                        "Pochette".to_string()
                                    } else {
                                        format!("File ({queue_len})")
                                    },
                                    palette,
                                )
                                .on_click(cx.listener(|this, _, _, cx| {
                                    cx.stop_propagation();
                                    this.now_playing_mobile_queue = !this.now_playing_mobile_queue;
                                    cx.notify();
                                })),
                            )
                        }),
                )
                // Contenu central : file virtualisée mobile OU pochette + contrôles centrés
                .child(if showing_queue_instead {
                    build_virtualized_queue(
                        "np-mob-queue-list",
                        Rc::clone(&queue_ids),
                        palette,
                        cx,
                    )
                    .into_any_element()
                } else {
                    div()
                        .flex_1()
                        .min_h_0()
                        .flex()
                        .flex_col()
                        .items_center()
                        .justify_center()
                        .gap(px(if is_mobile { 16.0 } else { 22.0 }))
                        // Grande pochette carrée 1:1 aux coins arrondis + bouton Cœur en haut à droite
                        .child(
                            div()
                                .relative()
                                .size(px(art_size))
                                .child(artwork_box(
                                    current.as_ref().and_then(|t| t.artwork_path.as_ref()),
                                    &title,
                                    art_size,
                                    24.0,
                                    palette,
                                ))
                                .when_some(current_id, |d, tid| {
                                    d.child(
                                        div()
                                            .id("np-fav")
                                            .absolute()
                                            .top(px(12.0))
                                            .right(px(12.0))
                                            .size(px(38.0))
                                            .rounded(px(Radii::PILL))
                                            .bg(palette.surface_elevated)
                                            .border_1()
                                            .border_color(palette.border_strong)
                                            .when(!palette.no_shadows, |d| {
                                                d.shadow(vec![BoxShadow {
                                                    color: palette.shadow_color,
                                                    offset: point(px(0.0), px(4.0)),
                                                    blur_radius: px(12.0),
                                                    spread_radius: px(0.0),
                                                }])
                                            })
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .cursor_pointer()
                                            .hover(move |s| s.bg(hover_bg))
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                cx.stop_propagation();
                                                this.toggle_favorite(tid);
                                                cx.notify();
                                            }))
                                            .child(icon_svg(
                                                if is_fav {
                                                    "icons/heart-filled.svg"
                                                } else {
                                                    "icons/heart.svg"
                                                },
                                                18.0,
                                                if is_fav {
                                                    palette.heart
                                                } else {
                                                    palette.text_primary
                                                },
                                            )),
                                    )
                                }),
                        )
                        // Métadonnées du morceau
                        .child(
                            div()
                                .w_full()
                                .max_w(px(460.0))
                                .flex()
                                .flex_col()
                                .items_center()
                                .gap(px(6.0))
                                .child(format_badge(specs, palette))
                                .child(
                                    div()
                                        .max_w_full()
                                        .text_size(px(if is_mobile { 20.0 } else { 24.0 }))
                                        .font_weight(gpui::FontWeight::EXTRA_BOLD)
                                        .text_color(palette.text_primary)
                                        .truncate()
                                        .child(title),
                                )
                                .child(
                                    div()
                                        .max_w_full()
                                        .text_size(px(if is_mobile { 13.5 } else { 15.0 }))
                                        .text_color(palette.text_secondary)
                                        .truncate()
                                        .child(subtitle),
                                ),
                        )
                        // Barre de progression + 5 boutons transport symétriques (Play strictement centré)
                        .child(
                            div()
                                .w_full()
                                .max_w(px(440.0))
                                .flex()
                                .flex_col()
                                .items_center()
                                .gap(px(12.0))
                                .child(
                                    div()
                                        .w_full()
                                        .flex()
                                        .items_center()
                                        .gap(px(10.0))
                                        .child(
                                            div()
                                                .w(px(44.0))
                                                .flex_shrink_0()
                                                .text_size(px(12.0))
                                                .font_weight(gpui::FontWeight::MEDIUM)
                                                .text_color(palette.text_muted)
                                                .child(format_seconds(position)),
                                        )
                                        .child(div().flex_1().child(interactive_slider(
                                            "np-seek-slider",
                                            progress,
                                            palette,
                                            move |r, _, cx| {
                                                seek_handle.update(cx, |this, cx| {
                                                    if duration > 0.05 {
                                                        this.seek_to(r as f64 * duration);
                                                        cx.notify();
                                                    }
                                                });
                                            },
                                        )))
                                        .child(
                                            div()
                                                .w(px(44.0))
                                                .flex_shrink_0()
                                                .flex()
                                                .justify_end()
                                                .text_size(px(12.0))
                                                .font_weight(gpui::FontWeight::MEDIUM)
                                                .text_color(palette.text_muted)
                                                .child(format_seconds(duration)),
                                        ),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .gap(px(if is_mobile { 10.0 } else { 16.0 }))
                                        .child(
                                            icon_button(
                                                "np-shuffle",
                                                "icons/shuffle.svg",
                                                17.0,
                                                38.0,
                                                shuffle_color,
                                                palette,
                                            )
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                cx.stop_propagation();
                                                this.toggle_shuffle();
                                                cx.notify();
                                            })),
                                        )
                                        .child(
                                            icon_button(
                                                "np-prev",
                                                "icons/prev.svg",
                                                20.0,
                                                42.0,
                                                palette.text_primary,
                                                palette,
                                            )
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                cx.stop_propagation();
                                                this.prev_track();
                                                cx.notify();
                                            })),
                                        )
                                        .child(
                                            play_circle_button(
                                                "np-play",
                                                app.playback.is_playing,
                                                56.0,
                                                palette,
                                            )
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                cx.stop_propagation();
                                                this.toggle_play();
                                                cx.notify();
                                            })),
                                        )
                                        .child(
                                            icon_button(
                                                "np-next",
                                                "icons/next.svg",
                                                20.0,
                                                42.0,
                                                palette.text_primary,
                                                palette,
                                            )
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                cx.stop_propagation();
                                                this.next_track();
                                                cx.notify();
                                            })),
                                        )
                                        .child(
                                            icon_button(
                                                "np-repeat",
                                                repeat_icon,
                                                17.0,
                                                38.0,
                                                repeat_color,
                                                palette,
                                            )
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                cx.stop_propagation();
                                                this.cycle_repeat();
                                                cx.notify();
                                            })),
                                        ),
                                ),
                        )
                        .into_any_element()
                }),
        )
        // Panneau droit File d'attente virtualisé (Desktop) avec coin bas-droit arrondi
        .when(show_side_queue, |d| {
            d.child(
                div()
                    .relative()
                    .w(px(330.0))
                    .h_full()
                    .flex_shrink_0()
                    .rounded_br(px(bottom_right_rounding))
                    .bg(palette.sidebar_bg)
                    .border_l_1()
                    .border_color(palette.border)
                    .p(px(20.0))
                    .flex()
                    .flex_col()
                    .gap(px(14.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_size(px(16.0))
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_color(palette.text_primary)
                                    .child("File d'attente"),
                            )
                            .child(
                                div()
                                    .text_size(px(12.0))
                                    .text_color(palette.text_muted)
                                    .child(format!("{queue_len} titres")),
                            ),
                    )
                    .child(build_virtualized_queue(
                        "np-desk-queue-list",
                        Rc::clone(&queue_ids),
                        palette,
                        cx,
                    )),
            )
        })
}

/// File d'attente virtualisée (`uniform_list`) : ne monte que les ~14 éléments visibles.
fn build_virtualized_queue(
    id: &'static str,
    queue_ids: Rc<Vec<i64>>,
    palette: &ThemePalette,
    cx: &mut Context<SonydyApp>,
) -> impl IntoElement {
    let count = queue_ids.len();
    let palette_copy = palette.clone();

    uniform_list(
        id,
        count,
        cx.processor(move |this, range: std::ops::Range<usize>, _window, cx| {
            let mut items = Vec::with_capacity(range.len());
            let hover_bg = palette_copy.surface_hover;
            for idx in range {
                if let Some(&tid) = queue_ids.get(idx)
                    && let Some(t) = this.track_by_id(tid).cloned()
                {
                    let is_cur = this.current_track_id == Some(tid);
                    let duration_str = t.duration_formatted();
                    items.push(
                        div()
                            .w_full()
                            .pb(px(4.0))
                            .child(
                                div()
                                    .id((id, tid as usize + idx * 1009))
                                    .w_full()
                                    .px(px(10.0))
                                    .py(px(8.0))
                                    .rounded(px(12.0))
                                    .flex()
                                    .items_center()
                                    .gap(px(10.0))
                                    .cursor_pointer()
                                    .when(is_cur, |d| d.bg(palette_copy.accent_soft))
                                    .when(!is_cur, |d| d.hover(move |s| s.bg(hover_bg)))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        cx.stop_propagation();
                                        this.play_track(tid, None);
                                        cx.notify();
                                    }))
                                    .child(artwork_box(
                                        t.artwork_path.as_ref(),
                                        &t.album,
                                        40.0,
                                        10.0,
                                        &palette_copy,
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
                                                    .text_size(px(13.2))
                                                    .font_weight(if is_cur {
                                                        gpui::FontWeight::SEMIBOLD
                                                    } else {
                                                        gpui::FontWeight::MEDIUM
                                                    })
                                                    .text_color(if is_cur {
                                                        palette_copy.accent
                                                    } else {
                                                        palette_copy.text_primary
                                                    })
                                                    .truncate()
                                                    .child(t.title),
                                            )
                                            .child(
                                                div()
                                                    .text_size(px(11.8))
                                                    .text_color(palette_copy.text_secondary)
                                                    .truncate()
                                                    .child(t.artist),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(11.8))
                                            .text_color(palette_copy.text_muted)
                                            .child(duration_str),
                                    ),
                            )
                            .into_any_element(),
                    );
                }
            }
            items
        }),
    )
    .flex_1()
    .min_h_0()
    .w_full()
}
