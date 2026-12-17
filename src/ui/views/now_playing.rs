use crate::app::{ActiveInput, SonydyApp};
use crate::models::track::format_seconds;
use crate::models::RepeatMode;
use crate::theme::{rgba_u8, Radii, ThemePalette};
use crate::ui::components::artwork::{artwork_box, artwork_box_pulsing};
use crate::ui::components::button::{eq_bars, glass_button, icon_button, icon_svg, play_circle_button};
use crate::ui::components::glass_panel::format_badge;
use crate::ui::components::slider::interactive_slider;
use crate::ui::components::track_row::ellipsized_track_title;
use crate::ui::layout::window_frame::effective_window_rounding;
use crate::ui::layout::LayoutMode;
use gpui::{
    canvas, div, ease_out_quint, fill, point, prelude::*, px, relative, size, uniform_list,
    Animation, AnimationExt, Bounds, BoxShadow, Context, CursorStyle, IntoElement, MouseButton,
    MouseDownEvent, MouseMoveEvent, ScrollStrategy, UniformListScrollHandle,
};
use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

/// Vue immersive En cours de lecture (fond flouté velouté plein cadre façon Gapless) :
/// - Ouverture progressive pas à pas depuis le bas (croissance fluide de la pochette et montée des contrôles).
/// - Pochette pure 1:1 redimensionnée dynamiquement selon largeur ET hauteur (zéro chevauchement).
/// - File d'attente numérotée (`1..N`) avec séparateurs fins, apparition progressive des lignes au scroll,
///   barre de recherche fond blanc et indicateur vertical roulant sur un trait fin (clic + glisser).
pub fn render_now_playing_view(
    app: &SonydyApp,
    layout: LayoutMode,
    stage_w: f32,
    stage_h: f32,
    bottom_rounding: f32,
    palette: &ThemePalette,
    cx: &mut Context<SonydyApp>,
) -> impl IntoElement {
    let is_mobile = layout == LayoutMode::Mobile;
    let is_desktop = layout.is_desktop_like();
    let show_side_queue = is_desktop && !app.queue_panel_hidden;
    let show_specs = app.settings.show_format_badges;

    let current = app.current_track().cloned();
    let title = current
        .as_ref()
        .map(|t| t.title.clone())
        .unwrap_or_else(|| "Aucun morceau en lecture".to_string());
    let subtitle = current
        .as_ref()
        .map(|t| {
            let base = t.display_subtitle(true, " — ");
            match t.year {
                Some(y) => format!("{base} ({y})"),
                None => base,
            }
        })
        .unwrap_or_else(|| "Choisissez une piste dans votre bibliothèque".to_string());
    let specs = current
        .as_ref()
        .map(|t| t.specs_label())
        .unwrap_or_else(|| "SONYDY AUDIO".to_string());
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
    let vol_handle = cx.entity().clone();
    let vol_ratio = if app.playback.muted {
        0.0
    } else {
        app.settings.volume.clamp(0.0, 1.0)
    };
    let context_label = app.playback_context_label.clone();

    let raw_queue = app.visible_queue();
    let total_queue_len = raw_queue.len();
    let q_filter = app.queue_search_query.trim().to_lowercase();
    let filtered_queue: Option<Rc<Vec<i64>>> = if q_filter.is_empty() {
        None
    } else {
        Some(Rc::new(
            raw_queue
                .iter()
                .copied()
                .filter(|&tid| {
                    app.track_by_id(tid).is_some_and(|t| {
                        t.title.to_lowercase().contains(&q_filter)
                            || t.artist.to_lowercase().contains(&q_filter)
                            || t.album.to_lowercase().contains(&q_filter)
                    })
                })
                .collect(),
        ))
    };
    let filtered_len = filtered_queue.as_ref().map_or(total_queue_len, |v| v.len());

    // Adaptation verticale et horizontale stricte : zéro chevauchement même à la taille minimale (380×620)
    let tight_v = stage_h < 630.0;
    let queue_w = if show_side_queue {
        app.effective_queue_panel_width(stage_w)
    } else {
        0.0
    };
    let left_stage_w = if show_side_queue {
        (stage_w - queue_w - 24.0).max(280.0)
    } else {
        stage_w
    };
    // La pochette reste fixe et rigide (seule son ombre colorée pulse autour)
    let overhead_v = if is_desktop {
        (if tight_v { 342.0 } else { 366.0 }) + (if show_specs { 30.0 } else { 0.0 })
    } else {
        // Hauteur réelle cumulée en mode Mini :
        // paddings (24) + Bibliothèque (38+10) + barre basse File (38+10) + titres (48) +
        // slider & transport (86) + gaps (28) + respiration (20) = 302 px
        (if tight_v { 290.0 } else { 306.0 }) + (if show_specs { 28.0 } else { 0.0 })
    };
    let max_art = match layout {
        LayoutMode::Wide => 372.0,
        LayoutMode::Desktop => 348.0,
        LayoutMode::Tablet => 340.0,
        LayoutMode::Mobile => 316.0,
    };
    // Taille fixe dédiée au plus petit format (fenêtre compacte minimale) pour garantir un cadrage
    // équilibré sans jamais toucher Bibliothèque ni la barre basse [+ / File / ♥]
    let avail_h = (stage_h - overhead_v).max(96.0);
    let avail_w = (left_stage_w - if is_mobile { 36.0 } else { 80.0 }).max(120.0);
    let art_size = if !is_desktop && stage_h <= 585.0 && stage_w <= 420.0 {
        228.0f32.min(avail_h).min(avail_w).floor()
    } else {
        avail_h.min(avail_w).clamp(96.0, max_art).floor()
    };
    let art_radius = if art_size < 160.0 { 16.0 } else { 22.0 };
    let art_use_large = art_size > 190.0;
    let play_btn_sz = if tight_v { 48.0 } else { 56.0 };

    let beat = if app.settings.beat_pulse && app.playback.is_playing {
        app.visual_beat.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let ambient_rgb = current
        .as_ref()
        .and_then(|t| t.ambient_rgb)
        .filter(|_| app.settings.ambient_glow);

    let sheet_open = !is_desktop && app.now_playing_mobile_queue;
    let border_hover = palette.border_hover;

    let queue_count_label = if q_filter.is_empty() {
        format!("{total_queue_len} titres")
    } else {
        format!("{filtered_len} / {total_queue_len}")
    };

    // Clones légers pour l'animation pas-à-pas de croissance + rebond rythmique de la pochette
    let art_path_anim = current.as_ref().and_then(|t| t.artwork_path.clone());
    let art_title_anim = title.clone();
    let art_palette_anim = *palette;
    let art_anim_key = app
        .np_anim_epoch
        .wrapping_mul(100_003)
        .wrapping_add(current_id.unwrap_or(0) as usize);

    let queue_resizing = app.queue_resizing;
    let accent_color = palette.accent;
    let border_strong = palette.border_strong;

    div()
        .id("now-playing-view")
        .relative()
        .flex_1()
        .min_h_0()
        .w_full()
        .flex()
        .flex_row()
        .when(queue_resizing, |d| d.cursor(CursorStyle::ResizeLeftRight))
        .on_mouse_move(cx.listener(move |this, ev: &MouseMoveEvent, window, cx| {
            if this.queue_resizing {
                if ev.pressed_button == Some(MouseButton::Left) {
                    cx.stop_propagation();
                    let csd_half = if effective_window_rounding(window) > 0.0 {
                        14.0
                    } else {
                        0.0
                    };
                    let right_edge = f32::from(window.viewport_size().width)
                        - csd_half
                        - if is_mobile { 10.0 } else { 19.0 };
                    let target_w = right_edge - f32::from(ev.position.x);
                    this.set_queue_panel_width(target_w, stage_w);
                    cx.notify();
                } else {
                    this.queue_resizing = false;
                    this.persist_queue_panel_width();
                    cx.notify();
                }
            }
        }))
        .on_mouse_up(
            MouseButton::Left,
            cx.listener(|this, _, _, cx| {
                if this.queue_resizing {
                    this.queue_resizing = false;
                    this.persist_queue_panel_width();
                    cx.notify();
                }
            }),
        )
        // Scène principale : en-tête fixe + pochette rebondissante + contrôles + barre basse Mini
        .child(
            div()
                .relative()
                .flex_1()
                .min_w_0()
                .h_full()
                .px(px(if is_mobile { 16.0 } else { 32.0 }))
                .pt(px(if tight_v { 10.0 } else { 14.0 }))
                .pb(px(if show_side_queue { 18.0 } else { 14.0 }))
                .flex()
                .flex_col()
                .gap(px(if tight_v { 8.0 } else { 12.0 }))
                // Barre d'action haute : retour à la bibliothèque et accès à la file
                .child(
                    div()
                        .w_full()
                        .flex_shrink_0()
                        .flex()
                        .items_center()
                        .gap(px(10.0))
                        .when(!is_desktop, |d| d.justify_center())
                        .when(is_desktop, |d| d.justify_between())
                        .child(
                            glass_button(
                                "np-close-btn",
                                Some("icons/chevron-down.svg"),
                                "Bibliothèque",
                                palette,
                            )
                            .on_click(cx.listener(|this, _, _, cx| {
                                cx.stop_propagation();
                                this.close_now_playing();
                                cx.notify();
                            })),
                        )
                        .child(
                            glass_button(
                                "lyrics-toggle",
                                None,
                                if app.lyrics.open {
                                    "Pochette"
                                } else {
                                    "Paroles"
                                },
                                palette,
                            )
                            .on_click(cx.listener(|this, _, _, cx| {
                                cx.stop_propagation();
                                this.lyrics.open = !this.lyrics.open;
                                cx.notify();
                            })),
                        )
                        .when(is_desktop, |d| {
                            d.child(
                                div()
                                    .id("np-toggle-queue-panel")
                                    .h(px(36.0))
                                    .px(px(13.0))
                                    .rounded(px(Radii::PILL))
                                    .bg(if show_side_queue {
                                        palette.accent_soft
                                    } else {
                                        palette.surface_elevated
                                    })
                                    .border_1()
                                    .border_color(if show_side_queue {
                                        palette.tinted_border
                                    } else {
                                        palette.border_strong
                                    })
                                    .flex()
                                    .items_center()
                                    .gap(px(7.0))
                                    .cursor_pointer()
                                    .hover(move |s| s.border_color(border_hover))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        cx.stop_propagation();
                                        this.toggle_queue_panel_hidden();
                                        cx.notify();
                                    }))
                                    .child(icon_svg(
                                        "icons/queue.svg",
                                        14.5,
                                        if show_side_queue {
                                            palette.accent
                                        } else {
                                            palette.text_primary
                                        },
                                    ))
                                    .child(
                                        div()
                                            .text_size(px(12.6))
                                            .font_weight(gpui::FontWeight::SEMIBOLD)
                                            .text_color(if show_side_queue {
                                                palette.accent
                                            } else {
                                                palette.text_primary
                                            })
                                            .child(if show_side_queue {
                                                "File"
                                            } else {
                                                "Afficher la file"
                                            }),
                                    ),
                            )
                        }),
                )
                // Centre : pochette qui grandit (68 % → 100 %) + rebond rythmique & ombre colorée pulsante
                .child(
                    div()
                        .flex_1()
                        .min_h_0()
                        .w_full()
                        .flex()
                        .flex_col()
                        .items_center()
                        .justify_center()
                        .gap(px(if tight_v {
                            8.0
                        } else if is_mobile {
                            12.0
                        } else {
                            18.0
                        }))
                        .when(app.lyrics.open, |d| {
                            d.child(super::lyrics::view(app, art_size, palette, cx))
                        })
                        .when(!app.lyrics.open, |d| {
                            d.child(
                                div()
                                    .w(px(art_size))
                                    .h(px(art_size))
                                    .flex_shrink_0()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .with_animation(
                                        ("np-cover-grow", art_anim_key),
                                        Animation::new(Duration::from_millis(340))
                                            .with_easing(ease_out_quint()),
                                        move |el, t| {
                                            // La carte pochette reste 100 % immobile et rigide une fois ouverte :
                                            // seul le halo d'ombre coloré tout autour pulse sur les sous-basses.
                                            let cur_sz = if t >= 0.999 {
                                                art_size
                                            } else {
                                                (art_size * (0.68 + 0.32 * t)).round()
                                            };
                                            let cur_r = art_radius * (0.72 + 0.28 * t);
                                            el.opacity(0.20 + 0.80 * t).child(artwork_box_pulsing(
                                                art_path_anim.as_ref(),
                                                &art_title_anim,
                                                cur_sz,
                                                cur_r,
                                                art_use_large,
                                                ambient_rgb,
                                                beat * t,
                                                &art_palette_anim,
                                            ))
                                        },
                                    ),
                            )
                        })
                        .child(
                            div()
                                .w_full()
                                .max_w(px(460.0))
                                .flex()
                                .flex_col()
                                .items_center()
                                .gap(px(4.0))
                                .when(show_specs, |d| d.child(format_badge(specs, palette)))
                                .child(
                                    div()
                                        .w_full()
                                        .font_weight(gpui::FontWeight::EXTRA_BOLD)
                                        .text_color(palette.text_primary)
                                        .child(crate::ui::components::track_row::title_line(
                                            &title,
                                            if tight_v {
                                                18.5
                                            } else if is_mobile {
                                                20.
                                            } else {
                                                24.
                                            },
                                            palette,
                                            true,
                                        )),
                                )
                                .child(
                                    div()
                                        .max_w_full()
                                        .text_size(px(if is_mobile { 13.2 } else { 15.0 }))
                                        .text_color(palette.text_secondary)
                                        .truncate()
                                        .child(subtitle),
                                )
                                .with_animation(
                                    ("np-meta-rise", app.np_anim_epoch),
                                    Animation::new(Duration::from_millis(320))
                                        .with_easing(ease_out_quint()),
                                    |el, t| el.opacity(0.15 + 0.85 * t).pt(px((1.0 - t) * 16.0)),
                                ),
                        )
                        .child(
                            div()
                                .w_full()
                                .max_w(px(440.0))
                                .flex()
                                .flex_col()
                                .items_center()
                                .gap(px(if tight_v { 8.0 } else { 12.0 }))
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
                                        .child(div().flex_1().child(
                                            crate::ui::components::slider::waveform_slider(
                                                "np-seek-slider",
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
                                            ),
                                        ))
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
                                                36.0,
                                                shuffle_color,
                                                palette,
                                            )
                                            .on_click(
                                                cx.listener(|this, _, _, cx| {
                                                    cx.stop_propagation();
                                                    this.toggle_shuffle();
                                                    cx.notify();
                                                }),
                                            ),
                                        )
                                        .child(
                                            icon_button(
                                                "np-prev",
                                                "icons/prev.svg",
                                                19.0,
                                                40.0,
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
                                                "np-play",
                                                app.playback.is_playing,
                                                play_btn_sz,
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
                                                "np-next",
                                                "icons/next.svg",
                                                19.0,
                                                40.0,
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
                                                "np-repeat",
                                                repeat_icon,
                                                17.0,
                                                36.0,
                                                repeat_color,
                                                palette,
                                            )
                                            .on_click(
                                                cx.listener(|this, _, _, cx| {
                                                    cx.stop_propagation();
                                                    this.cycle_repeat();
                                                    cx.notify();
                                                }),
                                            ),
                                        ),
                                )
                                // Barre utilitaire Bureau (loi de Fitts) : ♥ Favori · + Playlist · 🔊 Volume
                                .when(is_desktop, |d| {
                                    d.child(
                                        div()
                                            .pt(px(4.0))
                                            .px(px(12.0))
                                            .py(px(6.0))
                                            .rounded(px(Radii::PILL))
                                            .bg(palette.surface_elevated)
                                            .border_1()
                                            .border_color(palette.border)
                                            .flex()
                                            .items_center()
                                            .gap(px(8.0))
                                            .when_some(current_id, |bar, tid| {
                                                bar.child(
                                                    div()
                                                        .id("np-fav")
                                                        .size(px(32.0))
                                                        .rounded(px(Radii::PILL))
                                                        .flex()
                                                        .items_center()
                                                        .justify_center()
                                                        .cursor_pointer()
                                                        .on_click(cx.listener(
                                                            move |this, _, _, cx| {
                                                                cx.stop_propagation();
                                                                this.toggle_favorite(tid);
                                                                cx.notify();
                                                            },
                                                        ))
                                                        .child(icon_svg(
                                                            if is_fav {
                                                                "icons/heart-filled.svg"
                                                            } else {
                                                                "icons/heart.svg"
                                                            },
                                                            16.5,
                                                            if is_fav {
                                                                palette.heart
                                                            } else {
                                                                palette.text_secondary
                                                            },
                                                        )),
                                                )
                                                .child(
                                                    icon_button(
                                                        "np-add-playlist",
                                                        "icons/plus.svg",
                                                        15.5,
                                                        32.0,
                                                        palette.text_secondary,
                                                        palette,
                                                    )
                                                    .on_click(cx.listener(move |this, _, _, cx| {
                                                        cx.stop_propagation();
                                                        this.open_add_to_playlist_modal(tid);
                                                        cx.notify();
                                                    })),
                                                )
                                                .child(
                                                    div()
                                                        .w(px(1.0))
                                                        .h(px(18.0))
                                                        .bg(palette.border_strong),
                                                )
                                            })
                                            .child(
                                                icon_button(
                                                    "np-mute",
                                                    if app.playback.muted || vol_ratio <= 0.001 {
                                                        "icons/volume-mute.svg"
                                                    } else {
                                                        "icons/volume.svg"
                                                    },
                                                    15.5,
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
                                            .child(div().w(px(118.0)).child(interactive_slider(
                                                "np-volume-slider",
                                                vol_ratio,
                                                palette,
                                                move |r, _, cx| {
                                                    vol_handle.update(cx, |this, cx| {
                                                        this.set_volume(r);
                                                        cx.notify();
                                                    });
                                                },
                                            ))),
                                    )
                                })
                                .with_animation(
                                    ("np-controls-rise", app.np_anim_epoch),
                                    Animation::new(Duration::from_millis(360))
                                        .with_easing(ease_out_quint()),
                                    |el, t| el.opacity(0.15 + 0.85 * t).pt(px((1.0 - t) * 22.0)),
                                ),
                        ),
                )
                // Pied mobile / tablette : [+ playlist] — [∧ File] — [♥ favori] sur la même ligne
                .when(!is_desktop, |d| {
                    d.child(
                        div()
                            .w_full()
                            .flex_shrink_0()
                            .flex()
                            .items_center()
                            .justify_center()
                            .gap(px(12.0))
                            .when_some(current_id, |d, tid| {
                                d.child(
                                    div()
                                        .id("np-mob-add-playlist")
                                        .size(px(38.0))
                                        .rounded(px(Radii::PILL))
                                        .bg(palette.surface_elevated)
                                        .border_1()
                                        .border_color(palette.border_strong)
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .cursor_pointer()
                                        .hover(move |s| s.border_color(border_hover))
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            cx.stop_propagation();
                                            this.open_add_to_playlist_modal(tid);
                                            cx.notify();
                                        }))
                                        .child(icon_svg(
                                            "icons/plus.svg",
                                            16.5,
                                            palette.text_primary,
                                        )),
                                )
                            })
                            .child(
                                div()
                                    .id("np-open-queue-sheet")
                                    .h(px(38.0))
                                    .px(px(18.0))
                                    .rounded(px(Radii::PILL))
                                    .bg(palette.surface_elevated)
                                    .border_1()
                                    .border_color(palette.border_strong)
                                    .flex()
                                    .items_center()
                                    .gap(px(7.0))
                                    .cursor_pointer()
                                    .hover(move |s| s.border_color(border_hover))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        cx.stop_propagation();
                                        this.open_mobile_queue_sheet();
                                        cx.notify();
                                    }))
                                    .child(icon_svg(
                                        "icons/chevron-up.svg",
                                        15.5,
                                        palette.text_primary,
                                    ))
                                    .child(
                                        div()
                                            .text_size(px(13.0))
                                            .font_weight(gpui::FontWeight::SEMIBOLD)
                                            .text_color(palette.text_primary)
                                            .child("File"),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(11.8))
                                            .text_color(palette.text_muted)
                                            .child(format!("· {total_queue_len}")),
                                    ),
                            )
                            .when_some(current_id, |d, tid| {
                                d.child(
                                    div()
                                        .id("np-mob-fav")
                                        .size(px(38.0))
                                        .rounded(px(Radii::PILL))
                                        .bg(palette.surface_elevated)
                                        .border_1()
                                        .border_color(palette.border_strong)
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .cursor_pointer()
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
                                            17.5,
                                            if is_fav {
                                                palette.heart
                                            } else {
                                                palette.text_primary
                                            },
                                        )),
                                )
                            }),
                    )
                }),
        )
        // Poignée de redimensionnement libre + Panneau flottant circulaire File d'attente (Desktop)
        .when(show_side_queue, |d| {
            d.child(
                div()
                    .id("np-queue-resize-handle")
                    .w(px(14.0))
                    .h_full()
                    .flex_shrink_0()
                    .cursor(CursorStyle::ResizeLeftRight)
                    .flex()
                    .items_center()
                    .justify_center()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, _, cx| {
                            cx.stop_propagation();
                            this.queue_resizing = true;
                            cx.notify();
                        }),
                    )
                    .on_mouse_down(
                        MouseButton::Right,
                        cx.listener(|this, _, _, cx| {
                            cx.stop_propagation();
                            this.reset_queue_panel_width();
                            cx.notify();
                        }),
                    )
                    .child(
                        div()
                            .w(px(if queue_resizing { 4.0 } else { 3.0 }))
                            .h(px(48.0))
                            .rounded(px(Radii::PILL))
                            .bg(if queue_resizing {
                                accent_color
                            } else {
                                border_strong
                            }),
                    ),
            )
            .child(
                div()
                    .relative()
                    .w(px(queue_w))
                    .h_full()
                    .flex_shrink_0()
                    .py(px(10.0))
                    .pr(px(10.0))
                    .child(
                        div()
                            .size_full()
                            .rounded(px(18.0))
                            .bg(palette.surface_elevated)
                            .border_1()
                            .border_color(palette.border_strong)
                            .when(!palette.no_shadows, |card| {
                                card.shadow(vec![BoxShadow {
                                    color: palette.shadow_color,
                                    offset: point(px(0.0), px(8.0)),
                                    blur_radius: px(24.0),
                                    spread_radius: px(0.0),
                                }])
                            })
                            .p(px(18.0))
                            .flex()
                            .flex_col()
                            .gap(px(12.0))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .gap(px(8.0))
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .flex()
                                            .flex_col()
                                            .child(
                                                div()
                                                    .text_size(px(16.0))
                                                    .font_weight(gpui::FontWeight::BOLD)
                                                    .text_color(palette.text_primary)
                                                    .child("File d'attente"),
                                            )
                                            .child(
                                                div()
                                                    .w_full()
                                                    .truncate()
                                                    .text_size(px(11.8))
                                                    .text_color(palette.text_secondary)
                                                    .child(context_label),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap(px(6.0))
                                            .child(
                                                div()
                                                    .text_size(px(12.0))
                                                    .text_color(palette.text_muted)
                                                    .child(queue_count_label.clone()),
                                            )
                                            .child(
                                                icon_button(
                                                    "np-queue-recenter-desk",
                                                    "icons/recenter.svg",
                                                    14.0,
                                                    28.0,
                                                    palette.text_secondary,
                                                    palette,
                                                )
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    cx.stop_propagation();
                                                    this.scroll_queue_to_current();
                                                    cx.notify();
                                                })),
                                            ),
                                    ),
                            )
                            .child(render_queue_search_field(app, palette, cx))
                            .child(build_virtualized_queue(
                                "np-desk-queue-list",
                                filtered_len,
                                filtered_queue.clone(),
                                &app.queue_scroll_handle,
                                Rc::clone(&app.queue_visible_range),
                                palette,
                                cx,
                            )),
                    ),
            )
        })
        // Bottom Sheet étanche animée de la file d'attente (Mobile / Rétracté)
        .when(sheet_open, |d| {
            d.child(
                div()
                    .id("np-queue-sheet-backdrop")
                    .occlude()
                    .absolute()
                    .inset_0()
                    .rounded_b(px(bottom_rounding))
                    .bg(rgba_u8(0, 0, 0, 0.50))
                    .flex()
                    .flex_col()
                    .justify_end()
                    .on_click(cx.listener(|this, _, _, cx| {
                        cx.stop_propagation();
                        this.now_playing_mobile_queue = false;
                        if this.active_input == ActiveInput::QueueSearch {
                            this.active_input = ActiveInput::None;
                        }
                        cx.notify();
                    }))
                    .child(
                        div()
                            .id("np-queue-sheet-card")
                            .occlude()
                            .w_full()
                            .rounded_t(px(Radii::MODAL))
                            .rounded_b(px(bottom_rounding))
                            .bg(palette.surface)
                            .border_t_1()
                            .border_color(palette.border_strong)
                            .px(px(16.0))
                            .pt(px(10.0))
                            .pb(px(14.0))
                            .flex()
                            .flex_col()
                            .gap(px(12.0))
                            .on_click(|_, _, cx| {
                                cx.stop_propagation();
                            })
                            .child(
                                div()
                                    .id("np-queue-sheet-handle")
                                    .w_full()
                                    .py(px(4.0))
                                    .flex()
                                    .justify_center()
                                    .cursor_pointer()
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        cx.stop_propagation();
                                        this.now_playing_mobile_queue = false;
                                        if this.active_input == ActiveInput::QueueSearch {
                                            this.active_input = ActiveInput::None;
                                        }
                                        cx.notify();
                                    }))
                                    .child(
                                        div()
                                            .w(px(40.0))
                                            .h(px(4.0))
                                            .rounded(px(Radii::PILL))
                                            .bg(palette.border_strong),
                                    ),
                            )
                            .child(
                                div()
                                    .w_full()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .gap(px(8.0))
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap(px(8.0))
                                            .child(
                                                div()
                                                    .text_size(px(16.5))
                                                    .font_weight(gpui::FontWeight::EXTRA_BOLD)
                                                    .text_color(palette.text_primary)
                                                    .child("File d'attente"),
                                            )
                                            .child(
                                                div()
                                                    .text_size(px(12.2))
                                                    .text_color(palette.text_muted)
                                                    .child(queue_count_label),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap(px(4.0))
                                            .child(
                                                icon_button(
                                                    "np-queue-recenter-mob",
                                                    "icons/recenter.svg",
                                                    14.0,
                                                    30.0,
                                                    palette.text_secondary,
                                                    palette,
                                                )
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    cx.stop_propagation();
                                                    this.scroll_queue_to_current();
                                                    cx.notify();
                                                })),
                                            )
                                            .child(
                                                icon_button(
                                                    "np-queue-sheet-close",
                                                    "icons/close.svg",
                                                    15.0,
                                                    30.0,
                                                    palette.text_secondary,
                                                    palette,
                                                )
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    cx.stop_propagation();
                                                    this.now_playing_mobile_queue = false;
                                                    if this.active_input == ActiveInput::QueueSearch
                                                    {
                                                        this.active_input = ActiveInput::None;
                                                    }
                                                    cx.notify();
                                                })),
                                            ),
                                    ),
                            )
                            .child(render_queue_search_field(app, palette, cx))
                            .child(build_virtualized_queue(
                                "np-mob-queue-list",
                                filtered_len,
                                filtered_queue,
                                &app.queue_scroll_handle,
                                Rc::clone(&app.queue_visible_range),
                                palette,
                                cx,
                            ))
                            .with_animation(
                                ("np-queue-sheet-enter", app.sheet_anim_epoch),
                                Animation::new(Duration::from_millis(260))
                                    .with_easing(ease_out_quint()),
                                |el, t| el.h(relative(0.45 + 0.37 * t)).opacity(0.25 + 0.75 * t),
                            ),
                    ),
            )
        })
        // Croissance fluide du lecteur immersif depuis le dock bas
        .with_animation(
            ("np-view-expand", app.np_anim_epoch),
            Animation::new(Duration::from_millis(320)).with_easing(ease_out_quint()),
            |el, t| {
                el.opacity(0.15 + 0.85 * t)
                    .pt(px((1.0 - t) * 42.0))
                    .px(px((1.0 - t) * 16.0))
            },
        )
}

/// Champ de recherche dédié à la file d'attente :
/// - Au repos : blanc pur en thème clair, sombre thématisé (`surface_subtle`) en Noir OLED & Darcula.
/// - Au clic (focus) : passe en blanc pur `#FFFFFF` haute lisibilité sur les 3 thèmes.
fn render_queue_search_field(
    app: &SonydyApp,
    palette: &ThemePalette,
    cx: &mut Context<SonydyApp>,
) -> impl IntoElement {
    let focused = app.active_input == ActiveInput::QueueSearch;
    let is_placeholder = app.queue_search_query.is_empty() && !focused;
    let display = if is_placeholder {
        "Rechercher dans la file…".to_string()
    } else if focused {
        format!("{}|", app.queue_search_query)
    } else {
        app.queue_search_query.clone()
    };

    let use_white_bg = focused || !palette.is_dark;
    let field_bg = if use_white_bg {
        rgba_u8(255, 255, 255, 1.0)
    } else {
        palette.surface_subtle
    };
    let ink_primary = if use_white_bg {
        rgba_u8(28, 25, 23, 1.0)
    } else {
        palette.text_primary
    };
    let ink_muted = if use_white_bg {
        rgba_u8(108, 101, 94, 1.0)
    } else {
        palette.text_muted
    };
    let field_border = if focused {
        palette.accent
    } else if use_white_bg {
        rgba_u8(28, 25, 23, 0.16)
    } else {
        palette.border_strong
    };
    let clear_hover = if use_white_bg {
        rgba_u8(28, 25, 23, 0.08)
    } else {
        palette.surface_hover
    };

    div()
        .id("np-queue-search-field")
        .w_full()
        .h(px(38.0))
        .px(px(12.0))
        .rounded(px(Radii::CARD))
        .bg(field_bg)
        .border_1()
        .border_color(field_border)
        .flex()
        .items_center()
        .gap(px(8.0))
        .cursor_text()
        .on_click(cx.listener(|this, _, window, cx| {
            cx.stop_propagation();
            this.focus_handle.focus(window);
            this.active_input = ActiveInput::QueueSearch;
            cx.notify();
        }))
        .child(icon_svg(
            "icons/search.svg",
            14.5,
            if focused { palette.accent } else { ink_muted },
        ))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .text_size(px(13.0))
                .text_color(if is_placeholder {
                    ink_muted
                } else {
                    ink_primary
                })
                .child(display),
        )
        .when(!app.queue_search_query.is_empty(), |d| {
            d.child(
                div()
                    .id("np-queue-search-clear")
                    .size(px(24.0))
                    .rounded(px(Radii::PILL))
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor_pointer()
                    .hover(move |s| s.bg(clear_hover))
                    .on_click(cx.listener(|this, _, _, cx| {
                        cx.stop_propagation();
                        this.queue_search_query.clear();
                        this.scroll_queue_to_current();
                        cx.notify();
                    }))
                    .child(icon_svg("icons/close.svg", 12.0, ink_muted)),
            )
        })
}

/// Calcule le ratio exact `[0.0 ..= 1.0]` de défilement de la file (`offset / max_scroll`)
/// directement depuis `UniformListScrollState`, avec repli sûr sur la tranche visible.
fn queue_scroll_ratio(
    handle: &UniformListScrollHandle,
    visible_range: &Cell<(usize, usize)>,
    count: usize,
) -> Option<(f32, f32)> {
    let state = handle.0.borrow();
    if let Some(sz) = state.last_item_size {
        let viewport_h = f32::from(sz.item.height);
        let content_h = f32::from(sz.contents.height);
        let max_scroll = content_h - viewport_h;
        if max_scroll > 2.0 {
            let scrolled = (-f32::from(state.base_handle.offset().y)).clamp(0.0, max_scroll);
            return Some(((scrolled / max_scroll).clamp(0.0, 1.0), max_scroll));
        }
        return None;
    }

    let (vis_start, vis_end) = visible_range.get();
    let vis_len = vis_end.saturating_sub(vis_start).max(1);
    if count <= vis_len {
        return None;
    }
    let max_start = count.saturating_sub(vis_len).max(1);
    Some(((vis_start as f32 / max_start as f32).clamp(0.0, 1.0), 0.0))
}

/// File d'attente virtualisée numérotée (`1..N`) avec séparateurs fins, apparition fluide
/// des éléments au défilement et petit indicateur qui roule verticalement sur un trait fin.
pub fn build_virtualized_queue(
    id: &'static str,
    count: usize,
    filtered: Option<Rc<Vec<i64>>>,
    scroll_handle: &UniformListScrollHandle,
    visible_range: Rc<Cell<(usize, usize)>>,
    palette: &ThemePalette,
    cx: &mut Context<SonydyApp>,
) -> impl IntoElement {
    let palette_copy = palette.clone();
    let sep_color = palette.border.opacity(0.60);

    if count == 0 {
        return div()
            .flex_1()
            .min_h_0()
            .w_full()
            .flex()
            .items_center()
            .justify_center()
            .text_size(px(13.2))
            .text_color(palette.text_muted)
            .child("Aucun morceau correspondant dans la file")
            .into_any_element();
    }

    let range_for_list = Rc::clone(&visible_range);
    let range_for_canvas = Rc::clone(&visible_range);
    let range_for_click = Rc::clone(&visible_range);
    let range_for_drag = Rc::clone(&visible_range);

    let track_bounds_cell: Rc<Cell<Bounds<gpui::Pixels>>> = Rc::new(Cell::new(Bounds::default()));
    let bounds_for_canvas = Rc::clone(&track_bounds_cell);
    let bounds_for_click = Rc::clone(&track_bounds_cell);
    let bounds_for_drag = Rc::clone(&track_bounds_cell);

    let handle_for_canvas = scroll_handle.clone();
    let handle_for_click = scroll_handle.clone();
    let handle_for_drag = scroll_handle.clone();

    let rail_color = palette.border_strong.opacity(0.75);
    let pill_color = palette.accent;
    let pill_ring = palette.surface;

    div()
        .id((id, 900_001usize))
        .flex_1()
        .min_h_0()
        .w_full()
        .flex()
        .flex_row()
        .gap(px(6.0))
        .on_scroll_wheel(cx.listener(|_, _, _, cx| {
            // Repeint l'indicateur vertical en temps réel à chaque cran de molette
            cx.notify();
        }))
        .child(
            uniform_list(
                id,
                count,
                cx.processor(move |this, range: std::ops::Range<usize>, _window, cx| {
                    range_for_list.set((range.start, range.end));

                    let mut items = Vec::with_capacity(range.len());
                    let hover_bg = palette_copy.surface_hover;
                    let queue_ids = filtered
                        .as_ref()
                        .map_or_else(|| this.visible_queue(), |ids| ids.as_slice());
                    for idx in range {
                        if let Some(&tid) = queue_ids.get(idx)
                            && let Some(t) = this.track_by_id(tid)
                        {
                            let is_cur = this.current_track_id == Some(tid);
                            let duration_str = t.duration_formatted();
                            let rank_label = format!("{}", idx + 1);
                            let show_sep = idx + 1 < count;
                            let rank_cell = if is_cur {
                                eq_bars(
                                    ("queue-eq", tid as usize),
                                    this.playback.is_playing,
                                    palette_copy.accent,
                                )
                            } else {
                                div()
                                    .text_size(px(11.6))
                                    .font_weight(gpui::FontWeight::MEDIUM)
                                    .text_color(palette_copy.text_muted)
                                    .child(rank_label)
                                    .into_any_element()
                            };
                            items.push(
                                div()
                                    .w_full()
                                    .flex()
                                    .flex_col()
                                    .child(
                                        div()
                                            .id((id, tid as usize + idx * 1009))
                                            .group("queue-action")
                                            .w_full()
                                            .px(px(8.0))
                                            .py(px(7.0))
                                            .rounded(px(Radii::CONTROL))
                                            .flex()
                                            .items_center()
                                            .gap(px(9.0))
                                            .cursor_pointer()
                                            .when(is_cur, |d| d.bg(palette_copy.accent_soft))
                                            .when(!is_cur, |d| d.hover(move |s| s.bg(hover_bg)))
                                            .on_click(cx.listener(
                                                move |this, event: &gpui::ClickEvent, _, cx| {
                                                    cx.stop_propagation();
                                                    if let gpui::ClickEvent::Mouse(click) = event {
                                                        let dx = f32::from(
                                                            click.up.position.x
                                                                - click.down.position.x,
                                                        );
                                                        let dy = f32::from(
                                                            click.up.position.y
                                                                - click.down.position.y,
                                                        );
                                                        if dx < -64.0 && dy.abs() < 24.0 {
                                                            this.remove_queued(tid);
                                                            cx.notify();
                                                            return;
                                                        }
                                                        if dx.abs() > 10.0 || dy.abs() > 10.0 {
                                                            return;
                                                        }
                                                    }
                                                    this.play_track(tid, None);
                                                    cx.notify();
                                                },
                                            ))
                                            .child(
                                                div()
                                                    .w(px(30.0))
                                                    .flex_shrink_0()
                                                    .flex()
                                                    .items_center()
                                                    .justify_end()
                                                    .child(rank_cell),
                                            )
                                            .child(artwork_box(
                                                t.artwork_path.as_ref(),
                                                &t.album,
                                                38.0,
                                                Radii::CONTROL,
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
                                                            .text_size(px(13.0))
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
                                                            .child(ellipsized_track_title(
                                                                &t.title,
                                                                13.0,
                                                                &palette_copy,
                                                            )),
                                                    )
                                                    .child(
                                                        div()
                                                            .text_size(px(11.6))
                                                            .text_color(palette_copy.text_secondary)
                                                            .truncate()
                                                            .child(t.artist.clone()),
                                                    ),
                                            )
                                            .child(
                                                div()
                                                    .relative()
                                                    .w(px(40.0))
                                                    .flex_shrink_0()
                                                    .flex()
                                                    .justify_end()
                                                    .text_size(px(11.5))
                                                    .text_color(palette_copy.text_muted)
                                                    .child(
                                                        div()
                                                            .when(!is_cur, |d| {
                                                                d.group_hover("queue-action", |s| {
                                                                    s.opacity(0.0)
                                                                })
                                                            })
                                                            .child(duration_str),
                                                    )
                                                    .when(!is_cur, |d| {
                                                        d.child(
                                                            icon_button(
                                                                ("remove-queued", idx),
                                                                "icons/close.svg",
                                                                13.,
                                                                24.,
                                                                palette_copy.text_secondary,
                                                                &palette_copy,
                                                            )
                                                            .absolute()
                                                            .right_0()
                                                            .top(px(-4.))
                                                            .opacity(0.)
                                                            .group_hover("queue-action", |s| {
                                                                s.opacity(1.)
                                                            })
                                                            .on_click(cx.listener(
                                                                move |this, _, _, cx| {
                                                                    cx.stop_propagation();
                                                                    this.remove_queued(tid);
                                                                    cx.notify();
                                                                },
                                                            )),
                                                        )
                                                    }),
                                            ),
                                    )
                                    .child(
                                        div().w_full().px(px(10.0)).py(px(1.0)).child(
                                            div()
                                                .w_full()
                                                .h(px(1.0))
                                                .when(show_sep, |d| d.bg(sep_color)),
                                        ),
                                    )
                                    .with_animation(
                                        ("q-row-reveal", tid as usize),
                                        Animation::new(Duration::from_millis(160))
                                            .with_easing(ease_out_quint()),
                                        |el, t| el.opacity(t),
                                    )
                                    .into_any_element(),
                            );
                        }
                    }
                    items
                }),
            )
            .track_scroll(scroll_handle.clone())
            .flex_1()
            .min_h_0()
            .w_full(),
        )
        // Trait vertical représentant la file + petit indicateur arrondi qui roule dessus
        .child(
            div()
                .id((id, 900_002usize))
                .w(px(14.0))
                .h_full()
                .flex_shrink_0()
                .py(px(6.0))
                .cursor_pointer()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |_, ev: &MouseDownEvent, _, cx| {
                        cx.stop_propagation();
                        scrub_queue_to_y(
                            f32::from(ev.position.y),
                            bounds_for_click.get(),
                            &range_for_click,
                            &handle_for_click,
                            count,
                        );
                        cx.notify();
                    }),
                )
                .on_mouse_move(cx.listener(move |_, ev: &MouseMoveEvent, _, cx| {
                    if ev.pressed_button == Some(MouseButton::Left) {
                        cx.stop_propagation();
                        scrub_queue_to_y(
                            f32::from(ev.position.y),
                            bounds_for_drag.get(),
                            &range_for_drag,
                            &handle_for_drag,
                            count,
                        );
                        cx.notify();
                    }
                }))
                .child(
                    canvas(
                        move |bounds, _, _| {
                            bounds_for_canvas.set(bounds);
                            bounds
                        },
                        move |bounds, _, window, _| {
                            let h = f32::from(bounds.size.height);
                            if h < 36.0 {
                                return;
                            }
                            let Some((ratio, _)) =
                                queue_scroll_ratio(&handle_for_canvas, &range_for_canvas, count)
                            else {
                                return;
                            };

                            let cx_pos =
                                f32::from(bounds.origin.x) + f32::from(bounds.size.width) * 0.5;
                            let top_y = f32::from(bounds.origin.y);

                            // 1. Trait vertical fin (2 px de large, rayon 1 px <= w/2 pour quad_sdf net)
                            let line_w = 2.0f32;
                            let rail_bounds = Bounds::new(
                                point(px(cx_pos - line_w * 0.5), px(top_y)),
                                size(px(line_w), px(h)),
                            );
                            window.paint_quad(fill(rail_bounds, rail_color).corner_radii(px(1.0)));

                            // 2. Petit indicateur tactile (8×26 px, rayon 4 px == w/2) qui roule sur le trait
                            let ind_w = 8.0f32;
                            let ind_h = 26.0f32;
                            let travel = (h - ind_h).max(0.0);
                            let ind_y = top_y + travel * ratio;

                            // Halo discret 1 px autour de l'indicateur pour le détacher du trait
                            let ring_bounds = Bounds::new(
                                point(px(cx_pos - (ind_w + 2.0) * 0.5), px(ind_y - 1.0)),
                                size(px(ind_w + 2.0), px(ind_h + 2.0)),
                            );
                            window.paint_quad(fill(ring_bounds, pill_ring).corner_radii(px(5.0)));

                            let ind_bounds = Bounds::new(
                                point(px(cx_pos - ind_w * 0.5), px(ind_y)),
                                size(px(ind_w), px(ind_h)),
                            );
                            window.paint_quad(fill(ind_bounds, pill_color).corner_radii(px(4.0)));
                        },
                    )
                    .size_full(),
                ),
        )
        .into_any_element()
}

fn scrub_queue_to_y(
    mouse_y: f32,
    bounds: Bounds<gpui::Pixels>,
    visible_range: &Cell<(usize, usize)>,
    scroll_handle: &UniformListScrollHandle,
    count: usize,
) {
    let h = f32::from(bounds.size.height);
    if h <= 1.0 || count <= 1 {
        return;
    }
    let y_ratio = ((mouse_y - f32::from(bounds.origin.y)) / h).clamp(0.0, 1.0);
    if let Some((_, max_scroll)) = queue_scroll_ratio(scroll_handle, visible_range, count)
        && max_scroll > 2.0
    {
        scroll_handle
            .0
            .borrow()
            .base_handle
            .set_offset(point(px(0.0), px(-(y_ratio * max_scroll))));
        return;
    }
    let (vis_start, vis_end) = visible_range.get();
    let vis_len = vis_end.saturating_sub(vis_start).max(1);
    let max_start = count.saturating_sub(vis_len);
    let target = (y_ratio * max_start as f32).round() as usize;
    scroll_handle.scroll_to_item(target.min(count.saturating_sub(1)), ScrollStrategy::Top);
}
