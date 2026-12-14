use crate::app::{ActiveView, SearchFilter, SonydyApp};
use crate::audio::SUPPORTED_FORMAT_BADGES;
use crate::models::track::format_total_minutes;
use crate::theme::{rgba_u8, Radii, ThemePalette};
use crate::ui::components::album_card::render_album_card;
use crate::ui::components::artwork::artwork_box;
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
    div, ease_out_quint, list, point, prelude::*, px, Animation, AnimationExt, BoxShadow, Context,
    IntoElement,
};
use std::rc::Rc;
use std::time::Duration;

/// Seuil au-delà duquel Favoris / Recherche basculent en `uniform_list` virtualisée pleine hauteur.
pub const VIRTUALIZE_THRESHOLD: usize = 100;

/// Vue Accueil (« Tous les morceaux ») entièrement scrollable (`gpui::list`) :
/// - Slot 0 : en-tête épuré (Bureau : Tout lire + Aléatoire ; Mobile : 2 ronds blancs `[★]` et `[🔀]`)
/// - Slot 1 (Bureau / Tablette si albums présents) : bandeau compact « Reprendre l'écoute »
/// - En-tête du tableau triable `[ # | Nom ↑/↓ | Artiste | Lecture ↑/↓ | Durée ↑/↓ ]`
/// - Lignes du tableau virtualisées avec séparateurs fins 1 px + dégagement bas.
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
        layout != LayoutMode::Mobile && !app.albums.is_empty(),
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
    show_resume_strip: bool,
    layout: LayoutMode,
    top_pad: f32,
    bottom_clearance: f32,
    palette: &ThemePalette,
    cx: &mut Context<SonydyApp>,
) -> gpui::AnyElement {
    let track_count = active_ids.len();
    let is_empty_played = is_popular && track_count == 0;
    let resume_offset: usize = usize::from(show_resume_strip);
    let table_header_slot = 1 + resume_offset;
    let first_row_slot = table_header_slot + 1;

    let total_slots = if is_empty_played {
        2
    } else {
        first_row_slot + track_count + 1
    };

    let sort_tag = if sortable {
        app.settings.all_tracks_sort as u8
    } else {
        0
    };
    let layout_tag = ((layout as u8) << 1) | (show_resume_strip as u8);
    let sig = (total_slots, view_tag, sort_tag, layout_tag);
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

            // Slot optionnel : Bandeau compact « Reprendre l'écoute » (4 tuiles Bureau / 2 Tablette)
            if show_resume_strip && slot == 1 {
                return render_quick_resume_strip(this, layout, &palette_copy, cx)
                    .into_any_element();
            }

            // En-tête des colonnes du tableau (cliquable pour trier Nom / Lecture / Durée)
            if slot == table_header_slot {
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
            if slot == first_row_slot + track_count {
                return div().w_full().h(px(bottom_clearance)).into_any_element();
            }

            let idx = slot - first_row_slot;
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
                            (
                                "home-row-reveal",
                                tid as usize + (view_tag as usize) * 1_000_003,
                            ),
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

/// Bandeau compact « Reprendre l'écoute » (4 tuiles horizontales sur Bureau, 2 sur Tablette).
fn render_quick_resume_strip(
    app: &SonydyApp,
    layout: LayoutMode,
    palette: &ThemePalette,
    cx: &mut Context<SonydyApp>,
) -> impl IntoElement {
    let limit = if layout == LayoutMode::Desktop { 4 } else { 2 };
    let recent = app.recent_albums(limit);
    let current_album = app.current_track().map(|t| t.album.as_str());
    let is_playing = app.playback.is_playing;
    let hover_border = palette.border_hover;
    let link_hover = palette.surface_hover;
    let scale = app.font_scale();

    let mut row = div().w_full().flex().items_center().gap(px(10.0));
    for (idx, alb) in recent.into_iter().enumerate() {
        let Some(&first_id) = alb.track_ids.first() else {
            continue;
        };
        let is_cur_alb = current_album == Some(alb.title.as_str());
        let alb_tracks = alb.track_ids.clone();
        let ctx_label = format!("Depuis « {} »", alb.title);
        let play_icon = if is_cur_alb && is_playing {
            "icons/pause.svg"
        } else {
            "icons/play.svg"
        };

        let mut tile = div()
            .id(("quick-resume-tile", idx))
            .group("resume-tile")
            .flex_1()
            .min_w_0()
            .p(px(6.0))
            .pr(px(10.0))
            .rounded(px(Radii::CARD))
            .bg(if is_cur_alb {
                palette.accent_soft
            } else {
                palette.surface
            })
            .border_1()
            .border_color(if is_cur_alb {
                palette.tinted_border
            } else {
                palette.border
            })
            .flex()
            .items_center()
            .gap(px(10.0))
            .cursor_pointer()
            .hover(move |s| s.border_color(hover_border))
            .on_click(cx.listener(move |this, _, _, cx| {
                cx.stop_propagation();
                if is_cur_alb && this.playback.track_id.is_some() {
                    this.toggle_play();
                } else {
                    this.play_track_with_context(
                        first_id,
                        Some(alb_tracks.clone()),
                        ctx_label.clone(),
                    );
                }
                cx.notify();
            }));

        if !palette.no_shadows {
            tile = tile.shadow(vec![BoxShadow {
                color: palette.shadow_color,
                offset: point(px(0.0), px(2.0)),
                blur_radius: px(8.0),
                spread_radius: px(0.0),
            }]);
        }

        row = row.child(
            tile.child(artwork_box(
                alb.artwork_path.as_ref(),
                &alb.title,
                44.0,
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
                            .text_size(px(12.8 * scale))
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(if is_cur_alb {
                                palette.accent
                            } else {
                                palette.text_primary
                            })
                            .truncate()
                            .child(alb.title.clone()),
                    )
                    .child(
                        div()
                            .text_size(px(11.4 * scale))
                            .text_color(palette.text_secondary)
                            .truncate()
                            .child(alb.artist.clone()),
                    ),
            )
            .child(
                div()
                    .size(px(28.0))
                    .flex_shrink_0()
                    .rounded(px(Radii::PILL))
                    .bg(palette.accent)
                    .flex()
                    .items_center()
                    .justify_center()
                    .when(!is_cur_alb, |d| {
                        d.opacity(0.0)
                            .group_hover("resume-tile", |s| s.opacity(1.0))
                    })
                    .child(icon_svg(play_icon, 12.5, palette.accent_contrast)),
            ),
        );
    }

    div()
        .w_full()
        .pb(px(16.0))
        .flex()
        .flex_col()
        .gap(px(8.0))
        .child(
            div()
                .w_full()
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .text_size(px(13.0 * scale))
                        .font_weight(gpui::FontWeight::BOLD)
                        .text_color(palette.text_secondary)
                        .child("Reprendre l'écoute"),
                )
                .child(
                    div()
                        .id("resume-all-albums")
                        .px(px(8.0))
                        .py(px(3.0))
                        .rounded(px(Radii::CONTROL))
                        .text_size(px(12.0))
                        .font_weight(gpui::FontWeight::MEDIUM)
                        .text_color(palette.text_muted)
                        .cursor_pointer()
                        .hover(move |s| s.bg(link_hover))
                        .on_click(cx.listener(|this, _, _, cx| {
                            cx.stop_propagation();
                            this.navigate(ActiveView::Albums);
                            cx.notify();
                        }))
                        .child("Tous les albums ›"),
                ),
        )
        .child(row)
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
    let first_id = active_ids.first().copied();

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
        let total_secs: f64 = app.tracks.iter().map(|t| t.duration_secs).sum();
        format!(
            "{} titres · {} · {} albums",
            app.tracks.len(),
            format_total_minutes(total_secs),
            app.albums.len()
        )
    };

    let white_circle_bg = rgba_u8(255, 255, 255, 1.0);
    let white_circle_hover = rgba_u8(242, 238, 232, 1.0);
    let white_circle_border = palette.border_strong;
    let star_on_white = rgba_u8(154, 91, 6, 1.0);
    let shuffle_on_white = rgba_u8(28, 25, 23, 1.0);

    let play_all_ids = Rc::clone(&active_ids);
    let play_all_ctx = if is_popular {
        "Depuis « Populaires »"
    } else {
        "Depuis « Tous les morceaux »"
    };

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
        // - Sur Bureau/Tablette : CTA primaire « Tout lire » + bouton teinté « Aléatoire »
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
                    d.when_some(first_id, |d, tid| {
                        let ids_play = Rc::clone(&play_all_ids);
                        d.child(
                            primary_button(
                                if is_popular {
                                    "pop-play-all"
                                } else {
                                    "home-play-all"
                                },
                                Some("icons/play.svg"),
                                "Tout lire",
                                palette,
                            )
                            .on_click(cx.listener(move |this, _, _, cx| {
                                cx.stop_propagation();
                                this.play_track_with_context(
                                    tid,
                                    Some((*ids_play).clone()),
                                    play_all_ctx,
                                );
                                cx.notify();
                            })),
                        )
                    })
                    .when(!active_ids.is_empty(), |d| {
                        d.child(
                            tinted_button(
                                if is_popular {
                                    "pop-shuffle"
                                } else {
                                    "home-shuffle"
                                },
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
                    })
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
                    "Ajoutez votre dossier musical ou importez des fichiers audio. Votre collection, vos pochettes et vos formats haute résolution sont prêts instantanément.",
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

/// Résultats de recherche : affiche directement les morceaux par défaut (`SearchFilter::Tracks`),
/// avec filtres rapides (Morceaux / Albums / Tout) et bouton « Tout lire ».
pub fn render_search_view(
    app: &SonydyApp,
    layout: LayoutMode,
    content_width_px: f32,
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

    let matched_albums: Vec<_> = app
        .albums
        .iter()
        .filter(|a| {
            a.title.to_lowercase().contains(&q)
                || a.artist.to_lowercase().contains(&q)
                || a.genre
                    .as_deref()
                    .is_some_and(|g| g.to_lowercase().contains(&q))
        })
        .cloned()
        .collect();

    let match_count = matched_ids.len();
    let album_count = matched_albums.len();
    let filter = app.search_filter;
    let show_tracks = filter == SearchFilter::Tracks || filter == SearchFilter::All;
    let show_albums =
        (filter == SearchFilter::Albums || filter == SearchFilter::All) && !matched_albums.is_empty();
    let is_virtualized = filter == SearchFilter::Tracks && match_count > VIRTUALIZE_THRESHOLD;

    let first_id = matched_ids.first().copied();
    let queue = Rc::new(matched_ids);
    let play_all_queue = Rc::clone(&queue);
    let search_ctx = format!("Recherche « {} »", app.search_query.trim());

    let tracks_body = if !show_tracks {
        None
    } else if is_virtualized {
        Some(
            render_virtualized_track_list(
                "search-virtual-list",
                Rc::clone(&queue),
                TrackRowOptions {
                    show_rank: false,
                    playlist_id: None,
                    context_queue: Rc::clone(&queue),
                },
                layout,
                palette,
                cx,
            )
            .into_any_element(),
        )
    } else {
        let matched_tracks: Vec<_> = queue
            .iter()
            .filter_map(|&id| app.track_by_id(id).cloned())
            .collect();
        Some(
            render_track_list(
                app,
                &matched_tracks,
                TrackRowOptions {
                    show_rank: false,
                    playlist_id: None,
                    context_queue: Rc::clone(&queue),
                },
                layout,
                palette,
                cx,
            )
            .into_any_element(),
        )
    };

    let albums_section = if show_albums {
        let avail_w = content_width_px.min(1020.0).max(280.0);
        let gap = if is_mobile { 12.0 } else { 16.0 };
        let min_card_w = if is_mobile { 148.0 } else { 168.0 };
        let cols = (((avail_w + gap) / (min_card_w + gap)).floor() as usize).clamp(2, 5);
        let card_w = ((avail_w - gap * (cols as f32 - 1.0)) / cols as f32)
            .floor()
            .max(120.0);
        let cur_album = app.current_track().map(|t| t.album.as_str());
        let is_playing = app.playback.is_playing;

        let mut grid = div().flex().flex_wrap().gap(px(gap));
        for (idx, alb) in matched_albums.iter().enumerate() {
            let is_cur = cur_album == Some(alb.title.as_str());
            grid = grid.child(render_album_card(
                alb, idx, card_w, is_cur, is_playing, palette, scale, cx,
            ));
        }

        Some(
            div()
                .flex()
                .flex_col()
                .gap(px(10.0))
                .when(filter == SearchFilter::All, |d| {
                    d.child(
                        div()
                            .text_size(px(14.5 * scale))
                            .font_weight(gpui::FontWeight::BOLD)
                            .text_color(palette.text_primary)
                            .child("Albums"),
                    )
                })
                .child(grid),
        )
    } else if filter == SearchFilter::Albums {
        Some(
            glass_card(palette)
                .p(px(28.0))
                .flex()
                .justify_center()
                .text_size(px(13.5))
                .text_color(palette.text_secondary)
                .child("Aucun album correspondant."),
        )
    } else {
        None
    };

    let filter_pill = |id: &'static str,
                       label: String,
                       target: SearchFilter,
                       cx: &mut Context<SonydyApp>| {
        let active = filter == target;
        let hover_bg = palette.surface_hover;
        div()
            .id(id)
            .h(px(30.0))
            .px(px(12.0))
            .rounded(px(Radii::PILL))
            .bg(if active {
                palette.accent_soft
            } else {
                palette.surface
            })
            .border_1()
            .border_color(if active {
                palette.accent
            } else {
                palette.border
            })
            .flex()
            .items_center()
            .text_size(px(12.2))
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
            .cursor_pointer()
            .when(!active, |d| d.hover(move |s| s.bg(hover_bg)))
            .on_click(cx.listener(move |this, _, _, cx| {
                cx.stop_propagation();
                this.search_filter = target;
                cx.notify();
            }))
            .child(label)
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
                .items_end()
                .justify_between()
                .flex_wrap()
                .gap(px(10.0))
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
                                .child(format!("« {} »", app.search_query.trim())),
                        )
                        .child(
                            div()
                                .text_size(px(13.0))
                                .text_color(palette.text_secondary)
                                .child(format!(
                                    "{match_count} morceaux ({}) · {album_count} albums",
                                    format_total_minutes(total_secs)
                                )),
                        ),
                )
                .when_some(first_id, |d, tid| {
                    d.child(
                        primary_button(
                            "search-play-all",
                            Some("icons/play.svg"),
                            "Tout lire",
                            palette,
                        )
                        .on_click(cx.listener(move |this, _, _, cx| {
                            cx.stop_propagation();
                            this.play_track_with_context(
                                tid,
                                Some((*play_all_queue).clone()),
                                search_ctx.clone(),
                            );
                            cx.notify();
                        })),
                    )
                }),
        )
        .child(
            div()
                .flex()
                .items_center()
                .flex_wrap()
                .gap(px(7.0))
                .child(filter_pill(
                    "search-filter-tracks",
                    format!("Morceaux ({match_count})"),
                    SearchFilter::Tracks,
                    cx,
                ))
                .child(filter_pill(
                    "search-filter-albums",
                    format!("Albums ({album_count})"),
                    SearchFilter::Albums,
                    cx,
                ))
                .child(filter_pill(
                    "search-filter-all",
                    format!("Tout ({})", match_count + album_count),
                    SearchFilter::All,
                    cx,
                )),
        )
        // Morceaux TOUJOURS en premier lorsque présents
        .when_some(tracks_body, |d, body| d.child(body))
        .when_some(albums_section, |d, sec| d.child(sec))
}
