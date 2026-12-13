use crate::app::SonydyApp;
use crate::models::track::format_seconds;
use crate::models::RepeatMode;
use crate::theme::ThemePalette;
use crate::ui::components::artwork::artwork_box;
use crate::ui::components::button::{glass_button, icon_button, play_circle_button};
use crate::ui::components::glass_panel::format_badge;
use crate::ui::components::slider::interactive_slider;
use gpui::{div, linear_color_stop, linear_gradient, prelude::*, px, Context, IntoElement};

pub fn render_now_playing_overlay(
    app: &SonydyApp,
    palette: &ThemePalette,
    cx: &mut Context<SonydyApp>,
) -> impl IntoElement {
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

    // Construction de la file d'attente à droite
    let queue_ids = if app.queue.is_empty() {
        app.tracks.iter().map(|t| t.id).collect::<Vec<_>>()
    } else {
        app.queue.clone()
    };

    let mut queue_list = div().flex().flex_col().gap(px(4.0));
    for (idx, tid) in queue_ids.iter().copied().enumerate() {
        if let Some(t) = app.track_by_id(tid) {
            let is_cur = app.current_track_id == Some(tid);
            let hover_bg = palette.surface_hover;
            queue_list = queue_list.child(
                div()
                    .id(("np-queue-item", tid as usize + idx * 1009))
                    .w_full()
                    .px(px(10.0))
                    .py(px(8.0))
                    .rounded(px(10.0))
                    .flex()
                    .items_center()
                    .gap(px(10.0))
                    .cursor_pointer()
                    .when(is_cur, |d| d.bg(palette.accent_soft))
                    .when(!is_cur, |d| d.hover(move |s| s.bg(hover_bg)))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.play_track(tid, None);
                        cx.notify();
                    }))
                    .child(artwork_box(
                        t.artwork_path.as_ref(),
                        &t.album,
                        38.0,
                        8.0,
                        palette,
                    ))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap(px(1.0))
                            .child(
                                div()
                                    .text_size(px(13.2))
                                    .font_weight(if is_cur {
                                        gpui::FontWeight::SEMIBOLD
                                    } else {
                                        gpui::FontWeight::MEDIUM
                                    })
                                    .text_color(if is_cur {
                                        palette.accent
                                    } else {
                                        palette.text_primary
                                    })
                                    .truncate()
                                    .child(t.title.clone()),
                            )
                            .child(
                                div()
                                    .text_size(px(11.8))
                                    .text_color(palette.text_secondary)
                                    .truncate()
                                    .child(t.artist.clone()),
                            ),
                    )
                    .child(
                        div()
                            .text_size(px(11.8))
                            .text_color(palette.text_muted)
                            .child(t.duration_formatted()),
                    ),
            );
        }
    }

    div()
        .id("now-playing-overlay")
        .absolute()
        .inset_0()
        .bg(palette.overlay_bg)
        .flex()
        .flex_row()
        .on_click(|_, _, cx| {
            cx.stop_propagation();
        })
        // Halo doux d'arrière-plan
        .child(
            div()
                .absolute()
                .inset_0()
                .bg(linear_gradient(
                    135.0,
                    linear_color_stop(palette.ambient_primary, 0.0),
                    linear_color_stop(palette.ambient_secondary, 1.0),
                )),
        )
        // Scène principale gauche : grande pochette + contrôles
        .child(
            div()
                .relative()
                .flex_1()
                .h_full()
                .p(px(28.0))
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap(px(20.0))
                .child(
                    div()
                        .absolute()
                        .top(px(20.0))
                        .left(px(24.0))
                        .child(
                            glass_button(
                                "np-close-btn",
                                Some("icons/chevron-down.svg"),
                                "Réduire",
                                palette,
                            )
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.now_playing_open = false;
                                cx.notify();
                            })),
                        ),
                )
                .child(artwork_box(
                    current.as_ref().and_then(|t| t.artwork_path.as_ref()),
                    &title,
                    290.0,
                    22.0,
                    palette,
                ))
                .child(
                    div()
                        .max_w(px(480.0))
                        .flex()
                        .flex_col()
                        .items_center()
                        .gap(px(6.0))
                        .child(format_badge(specs, palette))
                        .child(
                            div()
                                .text_size(px(25.0))
                                .font_weight(gpui::FontWeight::BOLD)
                                .text_color(palette.text_primary)
                                .truncate()
                                .child(title),
                        )
                        .child(
                            div()
                                .text_size(px(14.8))
                                .text_color(palette.text_secondary)
                                .truncate()
                                .child(subtitle),
                        ),
                )
                .child(
                    div()
                        .w(px(440.0))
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
                                        .w(px(40.0))
                                        .text_size(px(12.0))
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
                                        .w(px(40.0))
                                        .flex()
                                        .justify_end()
                                        .text_size(px(12.0))
                                        .text_color(palette.text_muted)
                                        .child(format_seconds(duration)),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(12.0))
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
                                        this.prev_track();
                                        cx.notify();
                                    })),
                                )
                                .child(
                                    play_circle_button(
                                        "np-play",
                                        app.playback.is_playing,
                                        54.0,
                                        palette,
                                    )
                                    .on_click(cx.listener(|this, _, _, cx| {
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
                                        this.cycle_repeat();
                                        cx.notify();
                                    })),
                                )
                                .when_some(current_id, |d, tid| {
                                    d.child(
                                        icon_button(
                                            "np-fav",
                                            if is_fav {
                                                "icons/heart-filled.svg"
                                            } else {
                                                "icons/heart.svg"
                                            },
                                            18.0,
                                            38.0,
                                            if is_fav {
                                                palette.heart
                                            } else {
                                                palette.text_secondary
                                            },
                                            palette,
                                        )
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.toggle_favorite(tid);
                                            cx.notify();
                                        })),
                                    )
                                }),
                        ),
                ),
        )
        // Panneau droit : File d'attente
        .child(
            div()
                .relative()
                .w(px(330.0))
                .h_full()
                .flex_shrink_0()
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
                                .child(format!("{} titres", queue_ids.len())),
                        ),
                )
                .child(
                    div()
                        .id("np-queue-scroll")
                        .flex_1()
                        .min_h_0()
                        .overflow_y_scroll()
                        .child(queue_list),
                ),
        )
}
