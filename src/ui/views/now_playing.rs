use crate::app::{ActiveInput, SonydyApp};
use crate::models::track::format_seconds;
use crate::models::RepeatMode;
use crate::theme::{rgba_u8, Radii, ThemePalette};
use crate::ui::components::artwork::artwork_box;
use crate::ui::components::button::{glass_button, icon_button, icon_svg, play_circle_button};
use crate::ui::components::glass_panel::format_badge;
use crate::ui::components::slider::interactive_slider;
use crate::ui::layout::LayoutMode;
use gpui::{div, prelude::*, px, relative, uniform_list, Context, IntoElement};
use std::rc::Rc;

/// Vue immersive En cours de lecture (exclusive, fond 100 % opaque flouté sur la pochette) :
/// - En-tête : `Bibliothèque` à gauche, `+` (ajouter à une playlist) et `♥` (favori à fond
///   stable sans flash transparent au survol) à droite sur la même ligne.
/// - Pochette pure 1:1 aux coins arrondis (`24 px`), sans bouton superposé.
/// - Contrôles transport centrés symétriquement (`[Aléatoire] [Préc.] [Play] [Suiv.] [Répéter]`).
/// - En mode rétracté / mobile : bouton discret `∧ File` en bas ouvrant une **bottom sheet**
///   étanche avec poignée, barre de recherche interne et liste virtualisée de la file active.
pub fn render_now_playing_view(
    app: &SonydyApp,
    layout: LayoutMode,
    bottom_rounding: f32,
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

    let raw_queue: Vec<i64> = if app.queue.is_empty() {
        app.all_track_ids.clone()
    } else {
        app.queue.clone()
    };
    let total_queue_len = raw_queue.len();
    let q_filter = app.queue_search_query.trim().to_lowercase();
    let filtered_queue: Rc<Vec<i64>> = if q_filter.is_empty() {
        Rc::new(raw_queue)
    } else {
        Rc::new(
            raw_queue
                .into_iter()
                .filter(|&tid| {
                    app.track_by_id(tid).is_some_and(|t| {
                        t.title.to_lowercase().contains(&q_filter)
                            || t.artist.to_lowercase().contains(&q_filter)
                            || t.album.to_lowercase().contains(&q_filter)
                    })
                })
                .collect(),
        )
    };
    let filtered_len = filtered_queue.len();

    let art_size = match layout {
        LayoutMode::Desktop => 340.0,
        LayoutMode::Tablet => 290.0,
        LayoutMode::Mobile => 240.0,
    };

    let sheet_open = !show_side_queue && app.now_playing_mobile_queue;
    let border_hover = palette.border_hover;

    div()
        .id("now-playing-view")
        .relative()
        .flex_1()
        .min_h_0()
        .w_full()
        .flex()
        .flex_row()
        // Scène principale : en-tête (Bibliothèque | + & ♥) + pochette pure + contrôles centrés + ∧ File en bas
        .child(
            div()
                .relative()
                .flex_1()
                .min_w_0()
                .h_full()
                .px(px(if is_mobile { 18.0 } else { 32.0 }))
                .pt(px(16.0))
                .pb(px(if show_side_queue { 18.0 } else { 12.0 }))
                .flex()
                .flex_col()
                .gap(px(14.0))
                // Barre d'action haute : Bibliothèque à gauche, [+] et [♥] à droite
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
                                this.queue_search_query.clear();
                                if this.active_input == ActiveInput::QueueSearch {
                                    this.active_input = ActiveInput::None;
                                }
                                cx.notify();
                            })),
                        )
                        .when_some(current_id, |d, tid| {
                            d.child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(8.0))
                                    // Bouton + : ajouter le morceau en cours à une playlist
                                    .child(
                                        div()
                                            .id("np-add-playlist")
                                            .size(px(36.0))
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
                                    // Bouton Cœur : fond solide préservé (zéro flash transparent au survol)
                                    .child(
                                        div()
                                            .id("np-fav")
                                            .size(px(36.0))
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
                                    ),
                            )
                        }),
                )
                // Centre : pochette pure arrondie + métadonnées + barre de progression + transport centré
                .child(
                    div()
                        .flex_1()
                        .min_h_0()
                        .flex()
                        .flex_col()
                        .items_center()
                        .justify_center()
                        .gap(px(if is_mobile { 15.0 } else { 22.0 }))
                        .child(artwork_box(
                            current.as_ref().and_then(|t| t.artwork_path.as_ref()),
                            &title,
                            art_size,
                            24.0,
                            palette,
                        ))
                        .child(
                            div()
                                .w_full()
                                .max_w(px(460.0))
                                .flex()
                                .flex_col()
                                .items_center()
                                .gap(px(5.0))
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
                        ),
                )
                // Pied mobile / rétracté : bouton `∧ File` ouvrant la bottom sheet de la file
                .when(!show_side_queue, |d| {
                    d.child(
                        div()
                            .w_full()
                            .flex()
                            .justify_center()
                            .child(
                                div()
                                    .id("np-open-queue-sheet")
                                    .h(px(36.0))
                                    .px(px(16.0))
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
                                        this.now_playing_mobile_queue = true;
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
                            ),
                    )
                }),
        )
        // Panneau droit File d'attente virtualisé + barre de recherche (Desktop)
        .when(show_side_queue, |d| {
            d.child(
                div()
                    .relative()
                    .w(px(330.0))
                    .h_full()
                    .flex_shrink_0()
                    .rounded_br(px(bottom_rounding))
                    .bg(palette.sidebar_bg)
                    .border_l_1()
                    .border_color(palette.border)
                    .p(px(18.0))
                    .flex()
                    .flex_col()
                    .gap(px(12.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_size(px(16.0))
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .text_color(palette.text_primary)
                                    .child("File d'attente"),
                            )
                            .child(
                                div()
                                    .text_size(px(12.0))
                                    .text_color(palette.text_muted)
                                    .child(if q_filter.is_empty() {
                                        format!("{total_queue_len} titres")
                                    } else {
                                        format!("{filtered_len} / {total_queue_len}")
                                    }),
                            ),
                    )
                    .child(render_queue_search_field(app, palette, cx))
                    .child(build_virtualized_queue(
                        "np-desk-queue-list",
                        Rc::clone(&filtered_queue),
                        palette,
                        cx,
                    )),
            )
        })
        // Bottom Sheet étanche de la file d'attente (Mobile / Rétracté) avec recherche intégrée
        .when(sheet_open, |d| {
            d.child(
                div()
                    .id("np-queue-sheet-backdrop")
                    .occlude()
                    .absolute()
                    .inset_0()
                    .rounded_b(px(bottom_rounding))
                    .bg(rgba_u8(0, 0, 0, 0.52))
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
                            .h(relative(0.80))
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
                            // Poignée de fermeture centrée (`SheetHandle` 40×4 CamerInd)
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
                            // En-tête de la bottom sheet
                            .child(
                                div()
                                    .w_full()
                                    .flex()
                                    .items_center()
                                    .justify_between()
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
                                                    .child(if q_filter.is_empty() {
                                                        format!("{total_queue_len} titres")
                                                    } else {
                                                        format!("{filtered_len} / {total_queue_len}")
                                                    }),
                                            ),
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
                                            if this.active_input == ActiveInput::QueueSearch {
                                                this.active_input = ActiveInput::None;
                                            }
                                            cx.notify();
                                        })),
                                    ),
                            )
                            // Barre de recherche intégrée dans la bottom sheet
                            .child(render_queue_search_field(app, palette, cx))
                            // Liste virtualisée de la file active
                            .child(build_virtualized_queue(
                                "np-mob-queue-list",
                                filtered_queue,
                                palette,
                                cx,
                            )),
                    ),
            )
        })
}

/// Champ de recherche dédié à la file d'attente (bottom sheet mobile & panneau droit desktop).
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

    div()
        .id("np-queue-search-field")
        .w_full()
        .h(px(38.0))
        .px(px(12.0))
        .rounded(px(Radii::CARD))
        .bg(palette.surface_subtle)
        .border_1()
        .border_color(if focused {
            palette.accent
        } else {
            palette.border
        })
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
            if focused {
                palette.accent
            } else {
                palette.text_muted
            },
        ))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .text_size(px(13.0))
                .text_color(if is_placeholder {
                    palette.text_muted
                } else {
                    palette.text_primary
                })
                .child(display),
        )
        .when(!app.queue_search_query.is_empty(), |d| {
            d.child(
                icon_button(
                    "np-queue-search-clear",
                    "icons/close.svg",
                    12.0,
                    24.0,
                    palette.text_muted,
                    palette,
                )
                .on_click(cx.listener(|this, _, _, cx| {
                    cx.stop_propagation();
                    this.queue_search_query.clear();
                    cx.notify();
                })),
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
                                    .rounded(px(Radii::CONTROL))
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
                                            .w(px(42.0))
                                            .flex_shrink_0()
                                            .flex()
                                            .justify_end()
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
    .into_any_element()
}
