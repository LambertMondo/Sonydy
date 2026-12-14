use crate::app::{HomeTab, SonydyApp};
use crate::audio::SUPPORTED_FORMAT_BADGES;
use crate::models::track::format_total_minutes;
use crate::theme::{Radii, ThemePalette};
use crate::ui::components::album_card::render_album_card;
use crate::ui::components::button::{
    glass_button, primary_button, sonydy_brand_mark, tinted_button,
};
use crate::ui::components::glass_panel::{format_badge, glass_card};
use crate::ui::components::track_row::{render_virtualized_track_list, TrackRowOptions};
use crate::ui::layout::LayoutMode;
use gpui::{div, prelude::*, px, Context, IntoElement};
use std::rc::Rc;

/// Vue Accueil épurée :
/// - En-tête compact sur une ligne (titre + bouton Aléatoire aligné à droite)
/// - Switch à 2 onglets : « Tous les morceaux » | « Plus écoutés »
/// - Liste complète virtualisée (`uniform_list`) sans carte Spotlight redondante.
pub fn render_home_view(
    app: &SonydyApp,
    layout: LayoutMode,
    palette: &ThemePalette,
    cx: &mut Context<SonydyApp>,
) -> impl IntoElement {
    let scale = app.font_scale();
    let is_mobile = layout == LayoutMode::Mobile;

    if app.tracks.is_empty() {
        return render_empty_onboarding(layout, palette, scale, cx).into_any_element();
    }

    let total_plays: u64 = app.tracks.iter().map(|t| t.play_count).sum();
    let is_most_played = app.home_tab == HomeTab::MostPlayed;

    let active_ids = Rc::new(if is_most_played {
        app.most_played_ids.clone()
    } else {
        app.all_track_ids.clone()
    });
    let shuffle_ctx = Rc::clone(&active_ids);

    let title = if is_most_played {
        "Plus écoutés"
    } else {
        "Tous les morceaux"
    };
    let subtitle = if is_most_played && total_plays > 0 {
        format!(
            "{total_plays} écoutes · {} titres classés",
            app.tracks.len()
        )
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
            .flex_1()
            .h(px(34.0))
            .px(px(12.0))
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
                this.home_tab = target;
                cx.notify();
            }))
            .child(
                div()
                    .text_size(px(13.0 * scale))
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

    div()
        .flex_1()
        .min_h_0()
        .w_full()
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
                        this.start_shuffled_playback((*shuffle_ctx).clone());
                        cx.notify();
                    })),
                ),
        )
        // Switch 2 onglets : Tous les morceaux | Plus écoutés
        .child(
            div()
                .w_full()
                .max_w(px(400.0))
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
                    format!("Tous les morceaux ({})", app.tracks.len()),
                    !is_most_played,
                    HomeTab::AllTracks,
                    cx,
                ))
                .child(tab_btn(
                    "home-tab-top",
                    "Plus écoutés".to_string(),
                    is_most_played,
                    HomeTab::MostPlayed,
                    cx,
                )),
        )
        // Liste complète virtualisée
        .child(render_virtualized_track_list(
            if is_most_played {
                "home-most-played-list"
            } else {
                "home-all-tracks-list"
            },
            Rc::clone(&active_ids),
            TrackRowOptions {
                show_rank: is_most_played,
                playlist_id: None,
                context_queue: active_ids,
            },
            layout,
            palette,
            cx,
        ))
        .into_any_element()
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
    for t in &app.tracks {
        if t.title.to_lowercase().contains(&q)
            || t.artist.to_lowercase().contains(&q)
            || t.album.to_lowercase().contains(&q)
            || t.format.to_lowercase().contains(&q)
        {
            matched_ids.push(t.id);
            total_secs += t.duration_secs;
        }
    }

    let matched_albums: Vec<_> = app
        .albums
        .iter()
        .filter(|a| a.title.to_lowercase().contains(&q) || a.artist.to_lowercase().contains(&q))
        .take(if is_mobile { 2 } else { 5 })
        .cloned()
        .collect();

    let queue = Rc::new(matched_ids);

    let mut albums_grid = div()
        .flex()
        .flex_wrap()
        .gap(px(if is_mobile { 12.0 } else { 16.0 }));
    for (idx, alb) in matched_albums.iter().enumerate() {
        albums_grid = albums_grid.child(render_album_card(alb, idx, layout, palette, scale, cx));
    }

    div()
        .flex_1()
        .min_h_0()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(16.0))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(4.0))
                .child(
                    div()
                        .text_size(px((if is_mobile { 21.0 } else { 26.0 }) * scale))
                        .font_weight(gpui::FontWeight::EXTRA_BOLD)
                        .text_color(palette.text_primary)
                        .child(format!("« {} »", app.search_query)),
                )
                .child(
                    div()
                        .text_size(px(13.2))
                        .text_color(palette.text_secondary)
                        .child(format!(
                            "{} morceaux ({}) · {} albums",
                            queue.len(),
                            format_total_minutes(total_secs),
                            matched_albums.len()
                        )),
                ),
        )
        .when(!matched_albums.is_empty(), |d| {
            d.child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(8.0))
                    .child(
                        div()
                            .text_size(px(15.5 * scale))
                            .font_weight(gpui::FontWeight::BOLD)
                            .text_color(palette.text_primary)
                            .child("Albums"),
                    )
                    .child(albums_grid),
            )
        })
        .child(
            div()
                .flex_1()
                .min_h_0()
                .w_full()
                .flex()
                .flex_col()
                .gap(px(8.0))
                .child(
                    div()
                        .text_size(px(15.5 * scale))
                        .font_weight(gpui::FontWeight::BOLD)
                        .text_color(palette.text_primary)
                        .child("Morceaux"),
                )
                .child(render_virtualized_track_list(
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
                )),
        )
}
