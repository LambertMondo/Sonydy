use crate::app::{ActiveView, SonydyApp};
use crate::audio::SUPPORTED_FORMAT_BADGES;
use crate::models::track::format_total_minutes;
use crate::theme::{rgba_u8, Radii, ThemePalette};
use crate::ui::components::button::{
    glass_button, icon_button, icon_svg, primary_button, sonydy_brand_mark, tinted_button,
};
use crate::ui::components::glass_panel::{format_badge, glass_card};
use crate::ui::components::track_row::{
    render_single_track_row, render_track_list, render_track_table_header,
    render_virtualized_track_list, TrackRowOptions,
};
use crate::ui::layout::LayoutMode;
use gpui::{
    div, ease_out_quint, list, prelude::*, px, Animation, AnimationExt, Context, IntoElement,
};
use std::rc::Rc;
use std::time::Duration;

/// Seuil au-delà duquel Favoris / Recherche basculent en `uniform_list` virtualisée pleine hauteur.
pub const VIRTUALIZE_THRESHOLD: usize = 100;

/// Vue Accueil (« Tous les morceaux ») entièrement scrollable (`gpui::list`) :
/// - Slot 0 : en-tête épuré (sur Desktop : titre + Aléatoire ; sur Mobile : titre + 2 ronds blancs `[★]` et `[🔀]`)
/// - Slot 1 : en-tête du tableau triable `[ # | Nom ↑/↓ | Artiste | Lecture ↑/↓ | Durée ↑/↓ ]`
/// - Slots 2..=N+1 : lignes du tableau virtualisées avec séparateurs fins 1 px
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

    render_scrollable_track_table(
        app,
        0,
        Rc::new(app.all_track_ids.clone()),
        false,
        true,
        layout,
        top_pad,
        bottom_clearance,
        palette,
        cx,
    )
}

/// Vue dédiée « Populaires » (`ActiveView::MostPlayed`, entrée `★` du rail et icône `★` sur Mobile) :
/// affiche uniquement les morceaux déjà écoutés (`play_count > 0`) classés par écoutes décroissantes.
pub fn render_most_played_view(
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

    render_scrollable_track_table(
        app,
        1,
        Rc::new(app.most_played_ids.clone()),
        true,
        false,
        layout,
        top_pad,
        bottom_clearance,
        palette,
        cx,
    )
}

#[allow(clippy::too_many_arguments)]
fn render_scrollable_track_table(
    app: &SonydyApp,
    view_tag: u8,
    active_ids: Rc<Vec<i64>>,
    is_popular: bool,
    sortable: bool,
    layout: LayoutMode,
    top_pad: f32,
    bottom_clearance: f32,
    palette: &ThemePalette,
    cx: &mut Context<SonydyApp>,
) -> gpui::AnyElement {
    let track_count = active_ids.len();
    let is_empty_played = is_popular && track_count == 0;

    // Slot 0 = en-tête de vue ; si vide -> slot 1 = carte vide ; sinon slot 1 = en-tête tableau,
    // slots 2..=N+1 = lignes du tableau, slot N+2 = dégagement bas
    let total_slots = if is_empty_played { 2 } else { track_count + 3 };

    let sort_tag = if sortable {
        app.settings.all_tracks_sort as u8
    } else {
        0
    };
    let sig = (total_slots, view_tag, sort_tag, layout as u8);
    if app.home_list_sig.get() != sig {
        app.home_list_sig.set(sig);
        app.home_list_state.reset(total_slots);
    }

    let opts = TrackRowOptions {
        show_rank: is_popular,
        playlist_id: None,
        context_queue: Rc::clone(&active_ids),
    };
    let palette_copy = *palette;
    let sep_color = palette.border.opacity(0.65);
    let view_entity = cx.entity().clone();

    list(app.home_list_state.clone(), move |slot, _window, cx| {
        view_entity.update(cx, |this, cx| {
            // Slot 0 : En-tête de vue scrollable
            if slot == 0 {
                return render_view_header(
                    this,
                    is_popular,
                    layout,
                    top_pad,
                    Rc::clone(&active_ids),
                    &palette_copy,
                    cx,
                )
                .into_any_element();
            }

            // État vide de la page Populaires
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
                            .child(icon_svg("icons/star.svg", 32.0, palette_copy.text_muted))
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
                                        "Lancez un morceau : vos titres populaires apparaîtront ici.",
                                    ),
                            ),
                    )
                    .into_any_element();
            }

            // Slot 1 : En-tête des colonnes du tableau (cliquable pour trier Nom / Lecture / Durée)
            if slot == 1 {
                return div()
                    .w_full()
                    .bg(palette_copy.surface)
                    .border_t_1()
                    .border_l_1()
                    .border_r_1()
                    .border_color(palette_copy.border)
                    .rounded_t(px(Radii::CARD))
                    .px(px(6.0))
                    .pt(px(2.0))
                    .child(render_track_table_header(
                        sortable,
                        this.settings.all_tracks_sort,
                        layout,
                        &palette_copy,
                        cx,
                    ))
                    .into_any_element();
            }

            // Dernier slot : dégagement bas transparent pour la chrome flottante
            if slot == track_count + 2 {
                return div().w_full().h(px(bottom_clearance)).into_any_element();
            }

            let idx = slot - 2;
            let Some(&tid) = active_ids.get(idx) else {
                return div().w_full().into_any_element();
            };
            let Some(track) = this.track_by_id(tid).cloned() else {
                return div().w_full().into_any_element();
            };

            let is_last = idx + 1 == track_count;

            div()
                .w_full()
                .bg(palette_copy.surface)
                .border_l_1()
                .border_r_1()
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
                            ("home-row-reveal", tid as usize + (view_tag as usize) * 1_000_003),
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

fn render_view_header(
    app: &SonydyApp,
    is_popular: bool,
    layout: LayoutMode,
    top_pad: f32,
    active_ids: Rc<Vec<i64>>,
    palette: &ThemePalette,
    cx: &mut Context<SonydyApp>,
) -> impl IntoElement {
    let scale = app.font_scale();
    let is_mobile = layout == LayoutMode::Mobile;
    let total_plays: u64 = app.tracks.iter().map(|t| t.play_count).sum();
    let played_count = app.most_played_ids.len();

    let title = if is_popular {
        "Populaires"
    } else {
        "Tous les morceaux"
    };
    let subtitle = if is_popular {
        if played_count == 0 {
            "Aucune écoute enregistrée pour l'instant".to_string()
        } else {
            format!("{total_plays} écoutes · {played_count} titres écoutés")
        }
    } else {
        format!("{} titres dans votre bibliothèque", app.tracks.len())
    };

    let white_circle_bg = rgba_u8(255, 255, 255, 1.0);
    let white_circle_hover = rgba_u8(242, 238, 232, 1.0);
    let white_circle_border = palette.border_strong;
    // Couleurs dédiées fort contraste WCAG AA (> 5:1) sur fond blanc quel que soit le thème
    let star_on_white = rgba_u8(154, 91, 6, 1.0);
    let shuffle_on_white = rgba_u8(28, 25, 23, 1.0);

    div()
        .w_full()
        .pt(px(top_pad))
        .pb(px(if is_mobile { 12.0 } else { 14.0 }))
        .flex()
        .items_center()
        .justify_between()
        .gap(px(10.0))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .items_center()
                .gap(px(8.0))
                .when(is_mobile && is_popular, |d| {
                    d.child(
                        icon_button(
                            "popular-back-home",
                            "icons/chevron-left.svg",
                            18.0,
                            34.0,
                            palette.text_primary,
                            palette,
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            cx.stop_propagation();
                            this.navigate(ActiveView::Home);
                            cx.notify();
                        })),
                    )
                })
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
                ),
        )
        // Actions à droite :
        // - Sur Mobile : ronds blancs épurés `[★]` (Populaires) + `[🔀]` (Aléatoire) sur la même ligne
        // - Sur Desktop/Tablette : bouton teinté « Aléatoire » (Populaires est dans le rail gauche)
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .flex_shrink_0()
                .when(is_mobile && !is_popular, |d| {
                    d.child(
                        div()
                            .id("mob-home-popular-btn")
                            .size(px(36.0))
                            .rounded(px(18.0))
                            .bg(white_circle_bg)
                            .border_1()
                            .border_color(white_circle_border)
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor_pointer()
                            .hover(move |s| s.bg(white_circle_hover))
                            .on_click(cx.listener(|this, _, _, cx| {
                                cx.stop_propagation();
                                this.navigate(ActiveView::MostPlayed);
                                cx.notify();
                            }))
                            .child(icon_svg("icons/star.svg", 16.5, star_on_white)),
                    )
                })
                .when(is_mobile, |d| {
                    let ids_mob = Rc::clone(&active_ids);
                    d.child(
                        div()
                            .id("mob-home-shuffle-btn")
                            .size(px(36.0))
                            .rounded(px(18.0))
                            .bg(white_circle_bg)
                            .border_1()
                            .border_color(white_circle_border)
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor_pointer()
                            .hover(move |s| s.bg(white_circle_hover))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                cx.stop_propagation();
                                this.start_shuffled_playback((*ids_mob).clone());
                                cx.notify();
                            }))
                            .child(icon_svg("icons/shuffle.svg", 16.5, shuffle_on_white)),
                    )
                })
                .when(!is_mobile, |d| {
                    d.child(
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
                            "{match_count} résultat(s) · {}",
                            format_total_minutes(total_secs)
                        )),
                ),
        )
        .child(tracks_body)
}
