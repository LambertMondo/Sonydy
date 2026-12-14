use crate::app::{HomeTab, SonydyApp};
use crate::audio::SUPPORTED_FORMAT_BADGES;
use crate::models::track::format_total_minutes;
use crate::models::AllTracksSort;
use crate::theme::{Radii, ThemePalette};
use crate::ui::components::button::{
    glass_button, icon_svg, primary_button, sonydy_brand_mark, tinted_button,
};
use crate::ui::components::glass_panel::{format_badge, glass_card};
use crate::ui::components::track_row::{
    render_single_track_row, render_track_list, render_virtualized_track_list, TrackRowOptions,
};
use crate::ui::layout::LayoutMode;
use gpui::{
    div, ease_out_quint, list, prelude::*, px, Animation, AnimationExt, Context, IntoElement,
};
use std::rc::Rc;
use std::time::Duration;

/// Seuil au-delà duquel Favoris / Recherche basculent en `uniform_list` virtualisée pleine hauteur.
pub const VIRTUALIZE_THRESHOLD: usize = 100;

/// Vue Accueil entièrement scrollable (`gpui::list` virtualisé à hauteur variable) :
/// - Slot 0 : en-tête complet (titre + Aléatoire + switch Tous / Plus écoutés + tri A–Z / Durée)
///   qui défile naturellement avec la liste pour libérer 100 % de l'écran en lecture.
/// - Slots 1..=N : morceaux virtualisés avec séparateurs fins 1 px et apparition fluide un à un.
/// - Dernier slot : espace tampon transparent dégageant la dernière piste au-dessus du dock.
pub fn render_home_view(
    app: &SonydyApp,
    layout: LayoutMode,
    top_pad: f32,
    bottom_clearance: f32,
    palette: &ThemePalette,
    cx: &mut Context<SonydyApp>,
) -> impl IntoElement {
    let scale = app.font_scale();

    if app.tracks.is_empty() {
        return render_empty_onboarding(layout, palette, scale, cx).into_any_element();
    }

    let is_most_played = app.home_tab == HomeTab::MostPlayed;
    let active_ids = Rc::new(if is_most_played {
        app.most_played_ids.clone()
    } else {
        app.all_track_ids.clone()
    });
    let track_count = active_ids.len();
    let is_empty_played = is_most_played && track_count == 0;

    // 1 slot en-tête + (1 slot vide OU N slots pistes + 1 slot dégagement bas)
    let total_slots = if is_empty_played { 2 } else { track_count + 2 };

    // Synchronise `home_list_state` uniquement quand le jeu de données / onglet / tri / layout change
    // afin de préserver la position de scroll à 100 % pendant la lecture audio.
    let sig = (
        total_slots,
        app.home_tab as u8,
        app.settings.all_tracks_sort as u8,
        layout as u8,
    );
    if app.home_list_sig.get() != sig {
        app.home_list_sig.set(sig);
        app.home_list_state.reset(total_slots);
    }

    let opts = TrackRowOptions {
        show_rank: is_most_played,
        playlist_id: None,
        context_queue: Rc::clone(&active_ids),
    };
    let palette_copy = *palette;
    let sep_color = palette.border.opacity(0.65);
    let view_entity = cx.entity().clone();

    list(app.home_list_state.clone(), move |slot, _window, cx| {
        view_entity.update(cx, |this, cx| {
            // Slot 0 : En-tête scrollable complet (titre + Aléatoire + onglets + tri)
            if slot == 0 {
                return render_home_header(
                    this,
                    layout,
                    top_pad,
                    Rc::clone(&active_ids),
                    &palette_copy,
                    cx,
                )
                .into_any_element();
            }

            // État vide de l'onglet « Plus écoutés »
            if is_empty_played {
                return div()
                    .w_full()
                    .pb(px(bottom_clearance))
                    .child(
                        glass_card(&palette_copy)
                            .p(px(36.0))
                            .flex()
                            .flex_col()
                            .items_center()
                            .justify_center()
                            .gap(px(10.0))
                            .child(icon_svg("icons/headphones.svg", 32.0, palette_copy.text_muted))
                            .child(
                                div()
                                    .text_size(px(15.0 * this.font_scale()))
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_color(palette_copy.text_primary)
                                    .child("Aucun morceau écouté pour l'instant"),
                            )
                            .child(
                                div()
                                    .text_size(px(13.0))
                                    .text_color(palette_copy.text_secondary)
                                    .child(
                                        "Lancez un morceau : vos titres les plus écoutés apparaîtront ici.",
                                    ),
                            ),
                    )
                    .into_any_element();
            }

            // Dernier slot : espace tampon transparent dégageant le dock flottant / barre mobile
            if slot == track_count + 1 {
                return div().w_full().h(px(bottom_clearance)).into_any_element();
            }

            let idx = slot - 1;
            let Some(&tid) = active_ids.get(idx) else {
                return div().w_full().into_any_element();
            };
            let Some(track) = this.track_by_id(tid).cloned() else {
                return div().w_full().into_any_element();
            };

            let is_first = idx == 0;
            let is_last = idx + 1 == track_count;

            div()
                .w_full()
                .bg(palette_copy.surface)
                .border_l_1()
                .border_r_1()
                .when(is_first, |d| {
                    d.border_t_1().rounded_t(px(Radii::CARD)).pt(px(6.0))
                })
                .when(is_last, |d| {
                    d.border_b_1().rounded_b(px(Radii::CARD)).pb(px(6.0))
                })
                .border_color(palette_copy.border)
                .px(px(6.0))
                .flex()
                .flex_col()
                .child(
                    div()
                        .w_full()
                        .child(render_single_track_row(
                            this,
                            &track,
                            idx,
                            &opts,
                            layout,
                            &palette_copy,
                            cx,
                        ))
                        .with_animation(
                            ("home-row-reveal", tid as usize),
                            Animation::new(Duration::from_millis(160))
                                .with_easing(ease_out_quint()),
                            |el, t| el.opacity(t),
                        ),
                )
                .when(!is_last, |d| {
                    d.child(
                        div()
                            .w_full()
                            .px(px(10.0))
                            .py(px(1.0))
                            .child(div().w_full().h(px(1.0)).bg(sep_color)),
                    )
                })
                .into_any_element()
        })
    })
    .flex_1()
    .min_h_0()
    .w_full()
    .into_any_element()
}

fn render_home_header(
    app: &SonydyApp,
    layout: LayoutMode,
    top_pad: f32,
    active_ids: Rc<Vec<i64>>,
    palette: &ThemePalette,
    cx: &mut Context<SonydyApp>,
) -> impl IntoElement {
    let scale = app.font_scale();
    let is_mobile = layout == LayoutMode::Mobile;
    let total_plays: u64 = app.tracks.iter().map(|t| t.play_count).sum();
    let is_most_played = app.home_tab == HomeTab::MostPlayed;
    let played_count = app.most_played_ids.len();

    let title = if is_most_played {
        "Plus écoutés"
    } else {
        "Tous les morceaux"
    };
    let subtitle = if is_most_played {
        if played_count == 0 {
            "Aucune écoute enregistrée pour l'instant".to_string()
        } else {
            format!("{total_plays} écoutes · {played_count} titres écoutés")
        }
    } else {
        format!("{} titres dans votre bibliothèque", app.tracks.len())
    };

    let tab_btn = |id: &'static str,
                   label: String,
                   active: bool,
                   target: HomeTab,
                   cx: &mut Context<SonydyApp>| {
        let hover_bg = palette.surface_hover;
        div()
            .id(id)
            .when(!is_mobile, |d| d.flex_1())
            .h(px(32.0))
            .px(px(if is_mobile { 10.0 } else { 12.0 }))
            .rounded(px(Radii::CONTROL))
            .flex()
            .items_center()
            .justify_center()
            .cursor_pointer()
            .when(active, |d| {
                d.bg(palette.surface)
                    .border_1()
                    .border_color(palette.border_strong)
            })
            .when(!active, |d| d.hover(move |s| s.bg(hover_bg)))
            .on_click(cx.listener(move |this, _, _, cx| {
                cx.stop_propagation();
                this.set_home_tab(target);
                cx.notify();
            }))
            .child(
                div()
                    .text_size(px((if is_mobile { 12.4 } else { 13.0 }) * scale))
                    .font_weight(if active {
                        gpui::FontWeight::SEMIBOLD
                    } else {
                        gpui::FontWeight::MEDIUM
                    })
                    .text_color(if active {
                        palette.text_primary
                    } else {
                        palette.text_secondary
                    })
                    .truncate()
                    .child(label),
            )
    };

    let current_sort = app.settings.all_tracks_sort;
    let sort_chip = |id: &'static str,
                     label: &'static str,
                     active: bool,
                     next_sort: AllTracksSort,
                     cx: &mut Context<SonydyApp>| {
        let hover_bg = palette.surface_hover;
        div()
            .id(id)
            .h(px(32.0))
            .px(px(if is_mobile { 9.0 } else { 11.0 }))
            .rounded(px(Radii::CONTROL))
            .flex()
            .items_center()
            .justify_center()
            .cursor_pointer()
            .when(active, |d| {
                d.bg(palette.surface)
                    .border_1()
                    .border_color(palette.border_strong)
            })
            .when(!active, |d| d.hover(move |s| s.bg(hover_bg)))
            .on_click(cx.listener(move |this, _, _, cx| {
                cx.stop_propagation();
                this.set_all_tracks_sort(next_sort);
                cx.notify();
            }))
            .child(
                div()
                    .text_size(px((if is_mobile { 12.0 } else { 12.4 }) * scale))
                    .font_weight(if active {
                        gpui::FontWeight::SEMIBOLD
                    } else {
                        gpui::FontWeight::MEDIUM
                    })
                    .text_color(if active {
                        palette.accent
                    } else {
                        palette.text_secondary
                    })
                    .child(label),
            )
    };

    let next_alpha_sort = if current_sort == AllTracksSort::AlphaAsc {
        AllTracksSort::AlphaDesc
    } else {
        AllTracksSort::AlphaAsc
    };
    let next_duration_sort = if current_sort == AllTracksSort::DurationDesc {
        AllTracksSort::DurationAsc
    } else {
        AllTracksSort::DurationDesc
    };

    let all_tab_label = if is_mobile {
        "Tous".to_string()
    } else {
        format!("Tous les morceaux ({})", app.tracks.len())
    };
    let most_played_label = if is_mobile {
        "Populaires".to_string()
    } else if played_count > 0 {
        format!("Plus écoutés ({played_count})")
    } else {
        "Plus écoutés".to_string()
    };

    div()
        .w_full()
        .pt(px(top_pad))
        .pb(px(if is_mobile { 12.0 } else { 14.0 }))
        .flex()
        .flex_col()
        .gap(px(if is_mobile { 12.0 } else { 14.0 }))
        // En-tête compact : titre + bouton Aléatoire sur la même ligne
        .child(
            div()
                .w_full()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(10.0))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap(px(2.0))
                        .child(
                            div()
                                .text_size(px((if is_mobile { 21.0 } else { 25.0 }) * scale))
                                .font_weight(gpui::FontWeight::EXTRA_BOLD)
                                .text_color(palette.text_primary)
                                .truncate()
                                .child(title),
                        )
                        .child(
                            div()
                                .text_size(px(12.6 * scale))
                                .text_color(palette.text_secondary)
                                .truncate()
                                .child(subtitle),
                        ),
                )
                .child(
                    tinted_button(
                        "home-shuffle",
                        Some("icons/shuffle.svg"),
                        "Aléatoire",
                        palette,
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        cx.stop_propagation();
                        this.start_shuffled_playback((*active_ids).clone());
                        cx.notify();
                    })),
                ),
        )
        // Barre onglets ([Tous | Populaires] sur Mini, [Tous les morceaux | Plus écoutés] sur Bureau)
        // + sélecteur de tri [A–Z | Durée] sur la même ligne
        .child(
            div()
                .w_full()
                .flex()
                .when(!is_mobile, |d| d.flex_wrap())
                .items_center()
                .justify_between()
                .gap(px(if is_mobile { 6.0 } else { 10.0 }))
                .child(
                    div()
                        .when(!is_mobile, |d| d.w(px(370.0)).max_w_full())
                        .p(px(3.0))
                        .rounded(px(Radii::CARD))
                        .bg(palette.surface_subtle)
                        .border_1()
                        .border_color(palette.border)
                        .flex()
                        .items_center()
                        .gap(px(3.0))
                        .child(tab_btn(
                            "home-tab-all",
                            all_tab_label,
                            !is_most_played,
                            HomeTab::AllTracks,
                            cx,
                        ))
                        .child(tab_btn(
                            "home-tab-top",
                            most_played_label,
                            is_most_played,
                            HomeTab::MostPlayed,
                            cx,
                        )),
                )
                .when(!is_most_played, |d| {
                    d.child(
                        div()
                            .flex_shrink_0()
                            .p(px(3.0))
                            .rounded(px(Radii::CARD))
                            .bg(palette.surface_subtle)
                            .border_1()
                            .border_color(palette.border)
                            .flex()
                            .items_center()
                            .gap(px(3.0))
                            .child(sort_chip(
                                "home-sort-alpha",
                                current_sort.alpha_label(),
                                current_sort.is_alpha(),
                                next_alpha_sort,
                                cx,
                            ))
                            .child(sort_chip(
                                "home-sort-duration",
                                current_sort.duration_label(),
                                current_sort.is_duration(),
                                next_duration_sort,
                                cx,
                            )),
                    )
                }),
        )
}

fn render_empty_onboarding(
    layout: LayoutMode,
    palette: &ThemePalette,
    scale: f32,
    cx: &mut Context<SonydyApp>,
) -> impl IntoElement {
    let is_mobile = layout == LayoutMode::Mobile;
    let mut format_row = div().flex().flex_wrap().justify_center().gap(px(6.0));
    for badge in SUPPORTED_FORMAT_BADGES {
        format_row = format_row.child(format_badge(*badge, palette));
    }

    glass_card(palette)
        .p(px(if is_mobile { 24.0 } else { 42.0 }))
        .flex()
        .flex_col()
        .items_center()
        .gap(px(14.0))
        .child(sonydy_brand_mark(64.0, palette))
        .child(
            div()
                .text_size(px((if is_mobile { 21.0 } else { 25.0 }) * scale))
                .font_weight(gpui::FontWeight::EXTRA_BOLD)
                .text_color(palette.text_primary)
                .child("Bienvenue dans Sonydy"),
        )
        .child(
            div()
                .max_w(px(500.0))
                .text_size(px(14.0 * scale))
                .text_color(palette.text_secondary)
                .child(
                    "Ajoutez un dossier de musique ou importez vos fichiers audio. Sonydy lit tous vos formats nativement et extrait automatiquement les pochettes.",
                ),
        )
        .child(
            div()
                .pt(px(6.0))
                .flex()
                .flex_wrap()
                .justify_center()
                .gap(px(10.0))
                .child(
                    primary_button(
                        "onboarding-pick-folder",
                        Some("icons/folder.svg"),
                        "Choisir un dossier",
                        palette,
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        cx.stop_propagation();
                        this.pick_and_add_folder();
                        cx.notify();
                    })),
                )
                .child(
                    glass_button(
                        "onboarding-pick-files",
                        Some("icons/plus.svg"),
                        "Importer des fichiers",
                        palette,
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        cx.stop_propagation();
                        this.pick_and_add_files();
                        cx.notify();
                    })),
                ),
        )
        .child(div().pt(px(10.0)).max_w(px(600.0)).child(format_row))
}

/// Résultats de recherche : affiche directement les morceaux correspondants (sans bloc Albums devant).
pub fn render_search_view(
    app: &SonydyApp,
    layout: LayoutMode,
    palette: &ThemePalette,
    cx: &mut Context<SonydyApp>,
) -> impl IntoElement {
    let scale = app.font_scale();
    let is_mobile = layout == LayoutMode::Mobile;
    let q = app.search_query.trim().to_lowercase();

    let mut matched_ids = Vec::new();
    let mut total_secs = 0.0f64;
    for &tid in &app.all_track_ids {
        if let Some(t) = app.track_by_id(tid)
            && (t.title.to_lowercase().contains(&q)
                || t.artist.to_lowercase().contains(&q)
                || t.album.to_lowercase().contains(&q)
                || t.format.to_lowercase().contains(&q))
        {
            matched_ids.push(t.id);
            total_secs += t.duration_secs;
        }
    }

    let match_count = matched_ids.len();
    let is_virtualized = match_count > VIRTUALIZE_THRESHOLD;
    let queue = Rc::new(matched_ids);

    let tracks_body = if is_virtualized {
        render_virtualized_track_list(
            "search-virtual-list",
            Rc::clone(&queue),
            TrackRowOptions {
                show_rank: false,
                playlist_id: None,
                context_queue: queue,
            },
            layout,
            palette,
            cx,
        )
        .into_any_element()
    } else {
        let matched_tracks: Vec<_> = queue
            .iter()
            .filter_map(|&id| app.track_by_id(id).cloned())
            .collect();
        render_track_list(
            app,
            &matched_tracks,
            TrackRowOptions {
                show_rank: false,
                playlist_id: None,
                context_queue: queue,
            },
            layout,
            palette,
            cx,
        )
        .into_any_element()
    };

    div()
        .when(is_virtualized, |d| d.flex_1().min_h_0())
        .w_full()
        .flex()
        .flex_col()
        .gap(px(14.0))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(3.0))
                .child(
                    div()
                        .text_size(px((if is_mobile { 21.0 } else { 25.0 }) * scale))
                        .font_weight(gpui::FontWeight::EXTRA_BOLD)
                        .text_color(palette.text_primary)
                        .child(format!("« {} »", app.search_query)),
                )
                .child(
                    div()
                        .text_size(px(13.0))
                        .text_color(palette.text_secondary)
                        .child(format!(
                            "{match_count} morceaux ({})",
                            format_total_minutes(total_secs),
                        )),
                ),
        )
        .child(tracks_body)
}
