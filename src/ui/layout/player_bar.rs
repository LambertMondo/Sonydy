use crate::app::SonydyApp;
use crate::models::track::format_seconds;
use crate::models::RepeatMode;
use crate::theme::{Radii, ThemePalette};
use crate::ui::components::artwork::artwork_box;
use crate::ui::components::button::{icon_button, play_circle_button};
use crate::ui::components::glass_panel::{format_badge, glass_elevated};
use crate::ui::components::slider::interactive_slider;
use crate::ui::layout::LayoutMode;
use gpui::{div, prelude::*, px, relative, Context, IntoElement};

pub fn render_player_bar(
    app: &SonydyApp,
    layout: LayoutMode,
    palette: &ThemePalette,
    cx: &mut Context<SonydyApp>,
) -> impl IntoElement {
    let current = app.current_track().cloned();
    let title = current
        .as_ref()
        .map(|t| t.title.clone())
        .unwrap_or_else(|| "Prêt à écouter".to_string());
    let subtitle = current
        .as_ref()
        .map(|t| format!("{} · {}", t.artist, t.album))
        .unwrap_or_else(|| "Ajoutez vos musiques".to_string());
    let format_label = current
        .as_ref()
        .map(|t| t.format.clone())
        .unwrap_or_else(|| "AUDIO".to_string());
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

    // Mini-lecteur compact pour la disposition mobile / légère (< 600px)
    if layout == LayoutMode::Mobile {
        return div()
            .w_full()
            .px(px(10.0))
            .pb(px(8.0))
            .child(
                glass_elevated(palette)
                    .block_mouse_except_scroll()
                    .rounded(px(16.0))
                    .overflow_hidden()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .px(px(10.0))
                            .py(px(8.0))
                            .flex()
                            .items_center()
                            .gap(px(10.0))
                            .child(
                                div()
                                    .id("mobile-mini-open-np")
                                    .flex_1()
                                    .min_w_0()
                                    .flex()
                                    .items_center()
                                    .gap(px(10.0))
                                    .cursor_pointer()
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        cx.stop_propagation();
                                        this.open_now_playing(window, cx);
                                        cx.notify();
                                    }))
                                    .child(artwork_box(
                                        current.as_ref().and_then(|t| t.artwork_path.as_ref()),
                                        &title,
                                        40.0,
                                        Radii::CONTROL,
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
                                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                                    .text_color(palette.text_primary)
                                                    .truncate()
                                                    .child(title),
                                            )
                                            .child(
                                                div()
                                                    .text_size(px(11.5))
                                                    .text_color(palette.text_secondary)
                                                    .truncate()
                                                    .child(subtitle),
                                            ),
                                    ),
                            )
                            .child(
                                play_circle_button(
                                    "mob-play-toggle",
                                    app.playback.is_playing,
                                    36.0,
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
                                    "mob-next",
                                    "icons/next.svg",
                                    16.0,
                                    32.0,
                                    palette.text_primary,
                                    palette,
                                )
                                .on_click(cx.listener(|this, _, _, cx| {
                                    cx.stop_propagation();
                                    this.next_track();
                                    cx.notify();
                                })),
                            ),
                    )
                    // Fine ligne de progression arrondie et rentrée dans la courbe de la pilule
                    .child(
                        div()
                            .w_full()
                            .px(px(12.0))
                            .pb(px(7.0))
                            .child(
                                div()
                                    .w_full()
                                    .h(px(3.5))
                                    .rounded(px(999.0))
                                    .bg(palette.slider_track)
                                    .when(progress > 0.002, |d| {
                                        d.child(
                                            div()
                                                .h_full()
                                                .w(relative(progress.clamp(0.0, 1.0)))
                                                .rounded(px(999.0))
                                                .bg(palette.accent),
                                        )
                                    }),
                            ),
                    ),
            )
            .into_any_element();
    }

    let vol_ratio = if app.playback.muted {
        0.0
    } else {
        app.settings.volume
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
    let vol_handle = cx.entity().clone();
    let is_tablet = layout == LayoutMode::Tablet;

    div()
        .w_full()
        .px(px(if is_tablet { 14.0 } else { 22.0 }))
        .pb(px(14.0))
        .flex()
        .justify_center()
        .child(
            glass_elevated(palette)
                .block_mouse_except_scroll()
                .w_full()
                .max_w(px(1020.0))
                .px(px(16.0))
                .py(px(10.0))
                .flex()
                .items_center()
                .gap(px(if is_tablet { 12.0 } else { 18.0 }))
                // Gauche : Pochette cliquable + Titre + Cœur (largeur symétrique avec la droite pour centrer Play)
                .child(
                    div()
                        .w(px(if is_tablet { 164.0 } else { 236.0 }))
                        .flex_shrink_0()
                        .flex()
                        .items_center()
                        .gap(px(11.0))
                        .child(
                            div()
                                .id("dock-open-now-playing")
                                .cursor_pointer()
                                .hover(|s| s.opacity(0.92))
                                .on_click(cx.listener(|this, _, window, cx| {
                                    cx.stop_propagation();
                                    this.open_now_playing(window, cx);
                                    cx.notify();
                                }))
                                .child(artwork_box(
                                    current.as_ref().and_then(|t| t.artwork_path.as_ref()),
                                    &title,
                                    48.0,
                                    Radii::CONTROL,
                                    palette,
                                )),
                        )
                        .child(
                            div()
                                .id("dock-title-open-np")
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .flex_col()
                                .gap(px(1.5))
                                .cursor_pointer()
                                .on_click(cx.listener(|this, _, window, cx| {
                                    cx.stop_propagation();
                                    this.open_now_playing(window, cx);
                                    cx.notify();
                                }))
                                .child(
                                    div()
                                        .text_size(px(13.8))
                                        .font_weight(gpui::FontWeight::SEMIBOLD)
                                        .text_color(palette.text_primary)
                                        .truncate()
                                        .child(title),
                                )
                                .child(
                                    div()
                                        .text_size(px(12.0))
                                        .text_color(palette.text_secondary)
                                        .truncate()
                                        .child(subtitle),
                                ),
                        )
                        .when_some(current_id, |d, tid| {
                            d.child(
                                icon_button(
                                    "dock-fav",
                                    if is_fav {
                                        "icons/heart-filled.svg"
                                    } else {
                                        "icons/heart.svg"
                                    },
                                    16.0,
                                    32.0,
                                    if is_fav {
                                        palette.heart
                                    } else {
                                        palette.text_secondary
                                    },
                                    palette,
                                )
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    cx.stop_propagation();
                                    this.toggle_favorite(tid);
                                    cx.notify();
                                })),
                            )
                        }),
                )
                // Centre : Contrôles transport + barre de progression
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .items_center()
                        .gap(px(3.0))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(6.0))
                                .child(
                                    icon_button(
                                        "dock-shuffle",
                                        "icons/shuffle.svg",
                                        15.0,
                                        30.0,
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
                                        "dock-prev",
                                        "icons/prev.svg",
                                        17.0,
                                        34.0,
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
                                        "dock-play-toggle",
                                        app.playback.is_playing,
                                        40.0,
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
                                        "dock-next",
                                        "icons/next.svg",
                                        17.0,
                                        34.0,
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
                                        "dock-repeat",
                                        repeat_icon,
                                        15.0,
                                        30.0,
                                        repeat_color,
                                        palette,
                                    )
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        cx.stop_propagation();
                                        this.cycle_repeat();
                                        cx.notify();
                                    })),
                                ),
                        )
                        .child(
                            div()
                                .w_full()
                                .flex()
                                .items_center()
                                .gap(px(9.0))
                                .child(
                                    div()
                                        .w(px(44.0))
                                        .flex_shrink_0()
                                        .text_size(px(11.5))
                                        .font_weight(gpui::FontWeight::MEDIUM)
                                        .text_color(palette.text_muted)
                                        .child(format_seconds(position)),
                                )
                                .child(div().flex_1().child(interactive_slider(
                                    "dock-seek-slider",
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
                                        .text_size(px(11.5))
                                        .font_weight(gpui::FontWeight::MEDIUM)
                                        .text_color(palette.text_muted)
                                        .child(format_seconds(duration)),
                                ),
                        ),
                )
                // Droite : Format + Vue immersive + Volume (largeur symétrique avec la gauche pour centrer Play)
                .child(
                    div()
                        .w(px(if is_tablet { 164.0 } else { 236.0 }))
                        .flex_shrink_0()
                        .flex()
                        .items_center()
                        .justify_end()
                        .gap(px(6.0))
                        .when(!is_tablet && app.settings.show_format_badges, |d| {
                            d.child(format_badge(format_label, palette))
                        })
                        .child(
                            icon_button(
                                "dock-expand-np",
                                "icons/expand.svg",
                                15.0,
                                30.0,
                                palette.text_secondary,
                                palette,
                            )
                            .on_click(cx.listener(|this, _, window, cx| {
                                cx.stop_propagation();
                                this.open_now_playing(window, cx);
                                cx.notify();
                            })),
                        )
                        .child(
                            icon_button(
                                "dock-mute",
                                if app.playback.muted || vol_ratio <= 0.001 {
                                    "icons/volume-mute.svg"
                                } else {
                                    "icons/volume.svg"
                                },
                                16.0,
                                30.0,
                                palette.text_secondary,
                                palette,
                            )
                            .on_click(cx.listener(|this, _, _, cx| {
                                cx.stop_propagation();
                                this.toggle_mute();
                                cx.notify();
                            })),
                        )
                        .child(div().w(px(if is_tablet { 62.0 } else { 82.0 })).child(
                            interactive_slider(
                                "dock-volume-slider",
                                vol_ratio,
                                palette,
                                move |r, _, cx| {
                                    vol_handle.update(cx, |this, cx| {
                                        this.set_volume(r);
                                        cx.notify();
                                    });
                                },
                            ),
                        )),
                ),
        )
        .into_any_element()
}
