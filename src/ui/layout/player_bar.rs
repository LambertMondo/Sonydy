use crate::ui::components::frost::{glass, Bar};
use crate::ui::components::track_row::ellipsized_line;
use crate::app::SonydyApp;
use crate::models::track::format_seconds;
use crate::models::RepeatMode;
use crate::theme::{rgba_u8, Radii, ThemePalette};
use crate::ui::components::artwork::artwork_box_pulsing;
use crate::ui::components::button::{icon_button, icon_svg, play_circle_button};
use crate::ui::components::glass_panel::{format_badge, glass_elevated};
use crate::ui::components::slider::interactive_slider;
use crate::ui::layout::LayoutMode;
use crate::ui::views::now_playing::build_virtualized_queue;
use gpui::{div, prelude::*, px, relative, Context, IntoElement};
use std::rc::Rc;

pub fn render_player_bar(
    app: &SonydyApp,
    layout: LayoutMode,
    pane_width_px: f32,
    palette: &ThemePalette,
    cx: &mut Context<SonydyApp>,
) -> impl IntoElement {
    let current = app.current_track();
    let link_track = app.current_track_id;
    let title = current
        .as_ref()
        .map(|t| crate::i18n::title(&t.title).to_owned())
        .unwrap_or_else(|| crate::i18n::tr("Prêt à écouter", "Ready to play").to_string());
    // Mobile mini player: a single name (artist only) to make room for Previous
    let mobile_subtitle = current
        .as_ref()
        .map(|t| t.display_subtitle(false, " · "))
        .unwrap_or_else(|| crate::i18n::tr("Ajoutez vos musiques", "Add music").to_string());
    // Desktop dock: strict dedup (never `Artist · Artist`)
    let dock_subtitle = current
        .as_ref()
        .map(|t| t.display_subtitle(true, " · "))
        .unwrap_or_else(|| crate::i18n::tr("Ajoutez vos musiques", "Add music").to_string());
    let format_label = current
        .as_ref()
        .map(|t| t.format.clone())
        .unwrap_or_else(|| "AUDIO".to_string());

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

    // Compact mini player for mobile / very narrow panels (< 540 px):
    // plain subtitle (no album duplicate) + full controls [Prev] [Play/Pause] [Next]
    if layout == LayoutMode::Mobile || pane_width_px < 540.0 {
        return div()
            .w_full()
            .px(px(10.0))
            .pb(px(8.0))
            .child(
                glass_elevated(palette)
                    .relative()
                    .block_mouse_except_scroll()
                    .rounded(px(16.0))
                    .bg(gpui::transparent_black())
                    .child(glass(app, palette, Bar::Player, 15.))
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .relative()
                            .px(px(10.0))
                            .py(px(8.0))
                            .flex()
                            .items_center()
                            .gap(px(8.0))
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
                                    .child(artwork_box_pulsing(
                                        current.as_ref().and_then(|t| t.artwork_path.as_ref()),
                                        &title,
                                        40.0,
                                        Radii::CONTROL,
                                        false,
                                        app.settings.ambient_glow.then_some(palette.ambient_rgb),
                                        app.visual_beat,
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
                                                    .child(ellipsized_line(
                                                        &title, 13.2, palette,
                                                    )),
                                            )
                                            .child(
                                                div()
                                                    .text_size(px(11.5))
                                                    .text_color(palette.text_secondary)
                                                    .truncate()
                                                    .id("mini-artist")
                                                    .cursor_pointer()
                                                    .hover(|s| s.underline())
                                                    .on_click(cx.listener(move |this, _, _, cx| {
                                                        if let Some(id) = link_track {
                                                            cx.stop_propagation();
                                                            this.track_artist_sheet(id);
                                                            cx.notify();
                                                        }
                                                    }))
                                                    .child(mobile_subtitle),
                                            ),
                                    )
                                    .child(icon_svg(
                                        "icons/chevron-up.svg",
                                        14.0,
                                        palette.text_muted,
                                    )),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(2.0))
                                    .flex_shrink_0()
                                    .child(
                                        icon_button(
                                            "mob-prev",
                                            "icons/prev.svg",
                                            15.5,
                                            30.0,
                                            palette.text_primary,
                                            palette,
                                        )
                                        .on_click(
                                            cx.listener(|this, _, _, cx| {
                                                cx.stop_propagation();
                                                this.prev_track();
                                                cx.notify();
                                            }),
                                        ),
                                    )
                                    .child(
                                        play_circle_button(
                                            "mob-play-toggle",
                                            app.playback.is_playing,
                                            36.0,
                                            palette,
                                        )
                                        .on_click(
                                            cx.listener(|this, _, _, cx| {
                                                cx.stop_propagation();
                                                this.toggle_play();
                                                cx.notify();
                                            }),
                                        ),
                                    )
                                    .child(
                                        icon_button(
                                            "mob-next",
                                            "icons/next.svg",
                                            15.5,
                                            30.0,
                                            palette.text_primary,
                                            palette,
                                        )
                                        .on_click(
                                            cx.listener(|this, _, _, cx| {
                                                cx.stop_propagation();
                                                this.next_track();
                                                cx.notify();
                                            }),
                                        ),
                                    )
                                    .child(
                                        icon_button(
                                            "mob-open-queue",
                                            "icons/queue.svg",
                                            14.5,
                                            30.0,
                                            palette.text_secondary,
                                            palette,
                                        )
                                        .on_click(
                                            cx.listener(|this, _, _, cx| {
                                                cx.stop_propagation();
                                                this.toggle_library_queue();
                                                cx.notify();
                                            }),
                                        ),
                                    ),
                            ),
                    )
                    // Thin rounded progress line, inset within the pill's curve
                    .child(
                        div().relative().w_full().px(px(12.0)).pb(px(7.0)).child(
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

    // Width budget computed from the real panel width (`pane_width_px`)
    // so Play stays centered with no overlap at any size.
    let outer_px = if pane_width_px < 680.0 {
        12.0
    } else if is_tablet {
        14.0
    } else {
        22.0
    };
    let dock_w = (pane_width_px - outer_px * 2.0).max(500.0);
    let compact_dock = dock_w < 730.0;
    let card_px = if compact_dock { 12.0 } else { 16.0 };
    let col_gap = if compact_dock { 10.0 } else { 18.0 };
    let min_center_w = if compact_dock { 226.0 } else { 286.0 };
    let side_w = ((dock_w - card_px * 2.0 - col_gap * 2.0 - min_center_w) / 2.0)
        .floor()
        .clamp(124.0, 256.0);
    let art_sz = if compact_dock { 40.0 } else { 48.0 };
    let show_dock_format = app.settings.show_format_badges && dock_w >= 820.0;
    let show_dock_fav = dock_w >= 640.0;
    let current_id = current.as_ref().map(|t| t.id);
    let is_current_fav = current.as_ref().is_some_and(|t| t.is_favorite);
    let vol_w = if dock_w < 640.0 {
        48.0
    } else if compact_dock {
        56.0
    } else {
        76.0
    };
    let side_btn_sz = if compact_dock { 26.0 } else { 30.0 };
    let nav_btn_sz = if compact_dock { 30.0 } else { 34.0 };
    let play_btn_sz = if compact_dock { 36.0 } else { 40.0 };
    let transport_gap = if compact_dock { 3.0 } else { 6.0 };
    let time_col_w = if compact_dock { 38.0 } else { 44.0 };

    div()
        .w_full()
        .px(px(outer_px))
        .py(px(6.0))
        .flex()
        .justify_center()
        .child(
            glass_elevated(palette)
                .relative()
                .block_mouse_except_scroll()
                .w_full()
                .px(px(card_px))
                .min_h(px(76.0))
                .py(px(8.0))
                .bg(gpui::transparent_black())
                .child(glass(app, palette, Bar::Player, 15.))
                .flex()
                .items_center()
                .gap(px(col_gap))
                // Left: clickable cover (↑ chevron on hover) + full-width title / artist
                .child(
                    div()
                        .relative()
                        .group("dock-cover")
                        .w(px(side_w))
                        .flex_shrink_0()
                        .overflow_hidden()
                        .flex()
                        .items_center()
                        .gap(px(if compact_dock { 8.0 } else { 11.0 }))
                        .child(
                            div()
                                .id("dock-open-now-playing")
                                .relative()
                                .flex_shrink_0()
                                .cursor_pointer()
                                .on_click(cx.listener(|this, _, window, cx| {
                                    cx.stop_propagation();
                                    this.open_now_playing(window, cx);
                                    cx.notify();
                                }))
                                .child(artwork_box_pulsing(
                                    current.as_ref().and_then(|t| t.artwork_path.as_ref()),
                                    &title,
                                    art_sz,
                                    Radii::CONTROL,
                                    false,
                                    app.settings.ambient_glow.then_some(palette.ambient_rgb),
                                    app.visual_beat,
                                    palette,
                                ))
                                .child(
                                    div()
                                        .absolute()
                                        .inset_0()
                                        .rounded(px(Radii::CONTROL))
                                        .bg(rgba_u8(16, 14, 18, 0.52))
                                        .opacity(0.0)
                                        .group_hover("dock-cover", |s| s.opacity(1.0))
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .child(icon_svg(
                                            "icons/chevron-up.svg",
                                            16.0,
                                            rgba_u8(255, 252, 247, 1.0),
                                        )),
                                ),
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
                                        .text_size(px(if compact_dock { 13.0 } else { 13.8 }))
                                        .font_weight(gpui::FontWeight::SEMIBOLD)
                                        .text_color(palette.text_primary)
                                        .child(ellipsized_line(
                                            &title,
                                            if compact_dock { 13.0 } else { 13.8 },
                                            palette,
                                        )),
                                )
                                .child(
                                    div()
                                        .text_size(px(if compact_dock { 11.4 } else { 12.0 }))
                                        .text_color(palette.text_secondary)
                                        .flex()
                                        .min_w_0()
                                        .overflow_hidden()
                                        .child(
                                            div()
                                                .id("dock-artist")
                                                .truncate()
                                                .cursor_pointer()
                                                .hover(|s| s.underline())
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    if let Some(id) = link_track {
                                                        cx.stop_propagation();
                                                        this.track_artist_sheet(id);
                                                        cx.notify();
                                                    }
                                                }))
                                                .child(mobile_subtitle.clone()),
                                        )
                                        .when_some(
                                            current.filter(|_| dock_subtitle != mobile_subtitle),
                                            |d, t| {
                                                let key = t.album_key();
                                                d.child(
                                                    div()
                                                        .id("dock-album")
                                                        .truncate()
                                                        .cursor_pointer()
                                                        .hover(|s| s.underline())
                                                        .on_click(cx.listener(
                                                            move |this, _, _, cx| {
                                                                cx.stop_propagation();
                                                                this.album_sheet(&key);
                                                                cx.notify();
                                                            },
                                                        ))
                                                        .child(format!(" · {}", t.album)),
                                                )
                                            },
                                        ),
                                ),
                        ),
                )
                // Center: transport controls + progress bar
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
                                .gap(px(transport_gap))
                                .child(
                                    icon_button(
                                        "dock-shuffle",
                                        "icons/shuffle.svg",
                                        14.5,
                                        side_btn_sz,
                                        shuffle_color,
                                        palette,
                                    )
                                    .on_click(cx.listener(
                                        |this, _, _, cx| {
                                            cx.stop_propagation();
                                            this.toggle_shuffle();
                                            cx.notify();
                                        },
                                    )),
                                )
                                .child(
                                    icon_button(
                                        "dock-prev",
                                        "icons/prev.svg",
                                        16.5,
                                        nav_btn_sz,
                                        palette.text_primary,
                                        palette,
                                    )
                                    .on_click(cx.listener(
                                        |this, _, _, cx| {
                                            cx.stop_propagation();
                                            this.prev_track();
                                            cx.notify();
                                        },
                                    )),
                                )
                                .child(
                                    play_circle_button(
                                        "dock-play-toggle",
                                        app.playback.is_playing,
                                        play_btn_sz,
                                        palette,
                                    )
                                    .on_click(cx.listener(
                                        |this, _, _, cx| {
                                            cx.stop_propagation();
                                            this.toggle_play();
                                            cx.notify();
                                        },
                                    )),
                                )
                                .child(
                                    icon_button(
                                        "dock-next",
                                        "icons/next.svg",
                                        16.5,
                                        nav_btn_sz,
                                        palette.text_primary,
                                        palette,
                                    )
                                    .on_click(cx.listener(
                                        |this, _, _, cx| {
                                            cx.stop_propagation();
                                            this.next_track();
                                            cx.notify();
                                        },
                                    )),
                                )
                                .child(
                                    icon_button(
                                        "dock-repeat",
                                        repeat_icon,
                                        14.5,
                                        side_btn_sz,
                                        repeat_color,
                                        palette,
                                    )
                                    .on_click(cx.listener(
                                        |this, _, _, cx| {
                                            cx.stop_propagation();
                                            this.cycle_repeat();
                                            cx.notify();
                                        },
                                    )),
                                ),
                        )
                        .child(
                            div()
                                .w_full()
                                .flex()
                                .items_center()
                                .gap(px(if compact_dock { 6.0 } else { 9.0 }))
                                .child(
                                    div()
                                        .w(px(time_col_w))
                                        .flex_shrink_0()
                                        .text_size(px(11.2))
                                        .font_weight(gpui::FontWeight::MEDIUM)
                                        .text_color(palette.text_muted)
                                        .child(format_seconds(position)),
                                )
                                .child(div().flex_1().min_w(px(40.0)).child(interactive_slider(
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
                                        .w(px(time_col_w))
                                        .flex_shrink_0()
                                        .flex()
                                        .justify_end()
                                        .text_size(px(11.2))
                                        .font_weight(gpui::FontWeight::MEDIUM)
                                        .text_color(palette.text_muted)
                                        .child(format_seconds(duration)),
                                ),
                        ),
                )
                // Right: format (if enabled) + favorite ♥ + queue ☰ + volume (never clipping the title)
                .child(
                    div()
                        .w(px(side_w))
                        .flex_shrink_0()
                        .overflow_hidden()
                        .flex()
                        .items_center()
                        .justify_end()
                        .gap(px(if compact_dock { 3.0 } else { 5.0 }))
                        .when(show_dock_format, |d| {
                            d.child(format_badge(format_label, palette))
                        })
                        .when(show_dock_fav, |d| {
                            d.when_some(current_id, |d, tid| {
                                d.child(
                                    icon_button(
                                        "dock-fav",
                                        if is_current_fav {
                                            "icons/heart-filled.svg"
                                        } else {
                                            "icons/heart.svg"
                                        },
                                        14.5,
                                        side_btn_sz,
                                        if is_current_fav {
                                            palette.accent
                                        } else {
                                            palette.text_secondary
                                        },
                                        palette,
                                    )
                                    .on_click(cx.listener(
                                        move |this, _, _, cx| {
                                            cx.stop_propagation();
                                            this.toggle_favorite(tid);
                                            cx.notify();
                                        },
                                    )),
                                )
                            })
                        })
                        .child(
                            icon_button(
                                "dock-open-queue",
                                "icons/queue.svg",
                                15.0,
                                side_btn_sz,
                                if app.library_queue_open {
                                    palette.accent
                                } else {
                                    palette.text_secondary
                                },
                                palette,
                            )
                            .on_click(cx.listener(|this, _, _, cx| {
                                cx.stop_propagation();
                                this.toggle_library_queue();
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
                                15.5,
                                side_btn_sz,
                                palette.text_secondary,
                                palette,
                            )
                            .on_click(cx.listener(|this, _, _, cx| {
                                cx.stop_propagation();
                                this.toggle_mute();
                                cx.notify();
                            })),
                        )
                        .child(div().w(px(vol_w)).flex_shrink_0().child(interactive_slider(
                            "dock-volume-slider",
                            vol_ratio,
                            palette,
                            move |r, _, cx| {
                                vol_handle.update(cx, |this, cx| {
                                    this.set_volume(r);
                                    cx.notify();
                                });
                            },
                        ))),
                ),
        )
        .into_any_element()
}

pub fn render_library_queue(
    app: &SonydyApp,
    panel_height: Option<f32>,
    palette: &ThemePalette,
    cx: &mut Context<SonydyApp>,
) -> impl IntoElement {
    let pinned = panel_height.is_some();
    let queue_len = app.visible_queue().len();
    let context_label = app.playback_context_label.clone();
    div()
        .id("library-queue")
        .size_full()
        .min_h_0()
        .rounded(px(20.))
        .border_1()
        .border_b(px(0.5))
        .border_r(px(0.5))
        .border_color(palette.border_strong)
        .bg(palette.surface)
        .overflow_hidden()
        .block_mouse_except_scroll()
        .on_click(cx.listener(|_, _, _, cx| cx.stop_propagation()))
        .flex()
        .flex_col()
        .when_some(panel_height, |d, h| {
            d.child(side_player(app, h, palette, cx))
        })
        .child(
            div()
                .flex_1()
                .min_h_0()
                .w_full()
                .px(px(10.0))
                .pt(px(12.0))
                .pb(px(10.0))
                .flex()
                .flex_col()
                .gap(px(8.0))
                .child(
                    div()
                        .w_full()
                        .px(px(4.0))
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(6.0))
                        .child(
                            div()
                                .min_w_0()
                                .flex_1()
                                .flex()
                                .flex_col()
                                .child(
                                    div()
                                        .text_size(px(14.0))
                                        .font_weight(gpui::FontWeight::BOLD)
                                        .text_color(palette.text_primary)
                                        .child(crate::i18n::tr("File d'attente", "Queue")),
                                )
                                .child(
                                    div()
                                        .w_full()
                                        .text_size(px(11.5))
                                        .text_color(palette.text_secondary)
                                        .child(ellipsized_line(&context_label, 11.5, palette)),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(4.0))
                                .child(
                                    div()
                                        .text_size(px(11.4))
                                        .text_color(palette.text_muted)
                                        .child(crate::i18n::tracks(queue_len)),
                                )
                                .child(
                                    icon_button(
                                        "library-queue-recenter",
                                        "icons/recenter.svg",
                                        13.5,
                                        26.0,
                                        palette.text_secondary,
                                        palette,
                                    )
                                    .on_click(cx.listener(
                                        |this, _, _, cx| {
                                            cx.stop_propagation();
                                            this.scroll_library_queue_to_current();
                                            cx.notify();
                                        },
                                    )),
                                )
                                .when(!pinned, |d| {
                                    d.child(
                                        icon_button(
                                            "library-queue-close",
                                            "icons/close.svg",
                                            14.0,
                                            26.0,
                                            palette.text_secondary,
                                            palette,
                                        )
                                        .on_click(
                                            cx.listener(|this, _, _, cx| {
                                                cx.stop_propagation();
                                                this.library_queue_open = false;
                                                cx.notify();
                                            }),
                                        ),
                                    )
                                }),
                        ),
                )
                .child(build_virtualized_queue(
                    "library-queue-list",
                    queue_len,
                    None,
                    &app.library_queue_scroll_handle,
                    Rc::clone(&app.library_queue_visible_range),
                    palette,
                    cx,
                )),
        )
}

fn side_player(
    app: &SonydyApp,
    height: f32,
    palette: &ThemePalette,
    cx: &mut Context<SonydyApp>,
) -> impl IntoElement {
    let current = app.current_track();
    let title = current.map_or(crate::i18n::tr("Prêt à écouter", "Ready to play"), |t| t.title.as_str());
    // 410 px of text, controls and volume under the cover.
    let art_size = ((height - 410.) * 0.59).clamp(96., 270.);
    div()
        .relative()
        .w_full()
        .flex_shrink_0()
        .overflow_hidden()
        .px(px(20.))
        .py(px(14.))
        .border_b_1()
        .border_color(palette.border_strong)
        .flex()
        .flex_col()
        .gap(px(10.))
        .child(crate::ui::components::artwork::halo(app, palette))
        .child(
            div().absolute().right(px(12.)).top(px(12.)).child(
                icon_button(
                    "wide-open",
                    "icons/expand.svg",
                    16.,
                    26.,
                    palette.text_primary,
                    palette,
                )
                .on_click(cx.listener(|this, _, window, cx| {
                    cx.stop_propagation();
                    this.open_now_playing(window, cx);
                    cx.notify();
                })),
            ),
        )
        .child(
            div()
                .id("wide-cover")
                .mx_auto()
                .cursor_pointer()
                .on_click(cx.listener(|this, _, window, cx| {
                    cx.stop_propagation();
                    this.open_now_playing(window, cx);
                    cx.notify();
                }))
                .child(crate::ui::components::artwork::artwork_box_pulsing(
                    current.and_then(|t| t.artwork_path.as_ref()),
                    title,
                    art_size,
                    14.,
                    true,
                    app.settings.ambient_glow.then_some(palette.ambient_rgb),
                    app.visual_beat,
                    palette,
                )),
        )
        .child(playback_controls(app, false, true, palette, cx))
        .child(side_volume(app, palette, cx))
}

/// Volume under the transport of the wide side player, aligned on its width.
fn side_volume(
    app: &SonydyApp,
    palette: &ThemePalette,
    cx: &mut Context<SonydyApp>,
) -> impl IntoElement {
    let ratio = if app.playback.muted {
        0.
    } else {
        app.settings.volume.clamp(0., 1.)
    };
    let handle = cx.entity().clone();
    div()
        .w(px(224.))
        .mx_auto()
        .flex()
        .items_center()
        .gap(px(8.))
        .child(
            icon_button(
                "wide-mute",
                if ratio <= 0.001 {
                    "icons/volume-mute.svg"
                } else {
                    "icons/volume.svg"
                },
                15.5,
                30.,
                palette.text_secondary,
                palette,
            )
            .flex_shrink_0()
            .on_click(cx.listener(|this, _, _, cx| {
                cx.stop_propagation();
                this.toggle_mute();
                cx.notify();
            })),
        )
        .child(div().flex_1().min_w_0().child(interactive_slider(
            "wide-volume-slider",
            ratio,
            palette,
            move |r, _, cx| {
                handle.update(cx, |this, cx| {
                    this.set_volume(r);
                    cx.notify();
                });
            },
        )))
}

pub(crate) fn playback_controls(
    app: &SonydyApp,
    expanded: bool,
    show_favorite: bool,
    palette: &ThemePalette,
    cx: &mut Context<SonydyApp>,
) -> gpui::Div {
    let current = app.current_track();
    let link_id = current.map(|t| t.id);
    let link_accent = palette.accent;
    let title = current.map_or(crate::i18n::tr("Prêt à écouter", "Ready to play"), |t| t.title.as_str());
    let artist = current.map_or(crate::i18n::tr("Choisissez un morceau", "Choose a track"), |t| {
        crate::i18n::artist(t.artist.strip_suffix(" - Topic").unwrap_or(&t.artist))
    });
    let duration = app
        .playback
        .duration_secs
        .max(current.map_or(0., |t| t.duration_secs));
    let position = app.playback.position_secs.min(duration.max(0.));
    let progress = if duration > 0.05 {
        (position / duration) as f32
    } else {
        0.
    };

    let repeat_icon = match app.settings.repeat {
        RepeatMode::One => "icons/repeat-one.svg",
        _ => "icons/repeat.svg",
    };
    let repeat_color = if app.settings.repeat == RepeatMode::Off {
        palette.text_primary
    } else {
        palette.accent
    };
    let shuffle_color = if app.settings.shuffle {
        palette.accent
    } else {
        palette.text_primary
    };

    let seek_handle = cx.entity().clone();
    div()
        .w_full()
        .max_w(px(480.))
        .flex()
        .flex_col()
        .gap(px(if expanded { 14. } else { 10. }))
        .child(
            div()
                .flex()
                .items_center()
                .w_full()
                .gap(px(8.))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap(px(2.))
                        .child(
                            div()
                                .text_size(px(if expanded { 22. } else { 20. }))
                                .font_weight(gpui::FontWeight::EXTRA_BOLD)
                                .child(ellipsized_line(
                                    title,
                                    if expanded { 22. } else { 20. },
                                    palette,
                                )),
                        )
                        .child(
                            div()
                                .text_size(px(if expanded { 14. } else { 13. }))
                                .text_color(palette.text_secondary)
                                .id("playback-artist")
                                .cursor_pointer()
                                .hover(move |s| s.text_color(link_accent))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    if let Some(id) = link_id {
                                        cx.stop_propagation();
                                        this.track_artist_sheet(id);
                                        cx.notify();
                                    }
                                }))
                                .child(ellipsized_line(
                                    artist,
                                    if expanded { 14. } else { 13. },
                                    palette,
                                )),
                        ),
                )
                .when_some(current.filter(|_| show_favorite), |d, t| {
                    let id = t.id;
                    d.child(
                        icon_button(
                            "wide-fav",
                            if t.is_favorite {
                                "icons/heart-filled.svg"
                            } else {
                                "icons/heart.svg"
                            },
                            19.,
                            32.,
                            if t.is_favorite {
                                palette.accent
                            } else {
                                palette.text_secondary
                            },
                            palette,
                        )
                        .on_click(cx.listener(move |this, _, _, cx| {
                            cx.stop_propagation();
                            this.toggle_favorite(id);
                            cx.notify();
                        })),
                    )
                }),
        )
        // Interactive progress bar + time
        .child(
            div()
                .w_full()
                .flex()
                .flex_col()
                .gap(px(4.0))
                .child(crate::ui::components::slider::waveform_slider(
                    "wide-seek-slider",
                    progress,
                    palette,
                    app.waveform.clone(),
                    move |r, _, cx| {
                        seek_handle.update(cx, |this, cx| {
                            if duration > 0.05 {
                                this.seek_to(r as f64 * duration);
                                cx.notify();
                            }
                        });
                    },
                ))
                .child(
                    div()
                        .w_full()
                        .flex()
                        .items_center()
                        .justify_between()
                        .text_size(px(11.0))
                        .font_weight(gpui::FontWeight::MEDIUM)
                        .text_color(palette.text_muted)
                        .child(format_seconds(position))
                        .child(format_seconds(duration)),
                ),
        )
        .child(transport(app, expanded, shuffle_color, repeat_icon, repeat_color, palette, cx))
}

fn transport(
    app: &SonydyApp,
    expanded: bool,
    shuffle: gpui::Hsla,
    repeat_icon: &'static str,
    repeat: gpui::Hsla,
    palette: &ThemePalette,
    cx: &mut Context<SonydyApp>,
) -> gpui::Div {
    let (outer, inner, center, gap) = if expanded {
        (36., 46., 60., 9.)
    } else {
        (32., 40., 52., 7.)
    };
    let circle = |id: &'static str, icon, size, glyph, color, selected| {
        icon_button(id, icon, glyph, size, color, palette)
            .flex_shrink_0()
            .border_1()
            .border_color(if selected { palette.tinted_border } else { palette.border_strong })
            .bg(if selected { palette.accent_soft } else { palette.surface_elevated })
    };
    div().w_full().flex().items_center().justify_center().gap(px(gap))
        .child(circle("wide-shuffle", "icons/shuffle.svg", outer, 15., shuffle, app.settings.shuffle)
            .on_click(cx.listener(|this, _, _, cx| {
                cx.stop_propagation();
                this.toggle_shuffle();
                cx.notify();
            })))
        .child(circle("wide-prev", "icons/prev.svg", inner, 20., palette.text_primary, false)
            .on_click(cx.listener(|this, _, _, cx| {
                cx.stop_propagation();
                this.prev_track();
                cx.notify();
            })))
        .child(play_circle_button("wide-play-toggle", app.playback.is_playing, center, palette)
            .flex_shrink_0()
            .when(!palette.no_shadows, |d| d.shadow(vec![gpui::BoxShadow {
                color: palette.accent.opacity(0.23),
                offset: gpui::point(px(0.), px(4.)),
                blur_radius: px(14.),
                spread_radius: px(0.),
            }]))
            .on_click(cx.listener(|this, _, _, cx| {
                cx.stop_propagation();
                this.toggle_play();
                cx.notify();
            })))
        .child(circle("wide-next", "icons/next.svg", inner, 20., palette.text_primary, false)
            .on_click(cx.listener(|this, _, _, cx| {
                cx.stop_propagation();
                this.next_track();
                cx.notify();
            })))
        .child(circle("wide-repeat", repeat_icon, outer, 15., repeat, app.settings.repeat != RepeatMode::Off)
            .on_click(cx.listener(|this, _, _, cx| {
                cx.stop_propagation();
                this.cycle_repeat();
                cx.notify();
            })))
}
