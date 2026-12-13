use crate::app::{ActiveView, SonydyApp};
use crate::audio::SUPPORTED_FORMAT_BADGES;
use crate::models::track::format_total_minutes;
use crate::theme::ThemePalette;
use crate::ui::components::album_card::render_album_card;
use crate::ui::components::artwork::artwork_box;
use crate::ui::components::button::{glass_button, primary_button, sonydy_brand_mark};
use crate::ui::components::glass_panel::{accent_badge, format_badge, glass_card};
use crate::ui::components::track_row::{render_track_list, TrackRowOptions};
use crate::ui::layout::LayoutMode;
use gpui::{div, prelude::*, px, Context, IntoElement};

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

    let most_played = app.most_played_tracks();
    let top_track = most_played[0].clone();
    let top_id = top_track.id;
    let top_album_key = top_track.album_key();
    let total_plays: u64 = app.tracks.iter().map(|t| t.play_count).sum();
    let top_queue: Vec<i64> = most_played.iter().map(|t| t.id).collect();
    let top_queue_hero = top_queue.clone();
    let top_queue_list = top_queue.clone();

    let mut recent_albums_grid = div()
        .flex()
        .flex_wrap()
        .gap(px(if is_mobile { 12.0 } else { 16.0 }));
    for (idx, album) in app.albums.iter().take(if is_mobile { 4 } else { 5 }).enumerate() {
        recent_albums_grid =
            recent_albums_grid.child(render_album_card(album, idx, layout, palette, scale, cx));
    }

    let subtitle = if total_plays > 0 {
        format!(
            "{total_plays} écoutes enregistrées · {} titres dans votre bibliothèque",
            app.tracks.len()
        )
    } else {
        format!(
            "{} titres prêts à être écoutés · Tous formats audio lus nativement",
            app.tracks.len()
        )
    };

    div()
        .flex()
        .flex_col()
        .gap(px(if is_mobile { 18.0 } else { 24.0 }))
        // En-tête
        .child(
            div()
                .flex()
                .items_end()
                .justify_between()
                .flex_wrap()
                .gap(px(12.0))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(4.0))
                        .child(
                            div()
                                .text_size(px(11.0))
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .text_color(palette.accent)
                                .child("VOTRE ÉCOUTE"),
                        )
                        .child(
                            div()
                                .text_size(px((if is_mobile { 22.0 } else { 28.0 }) * scale))
                                .font_weight(gpui::FontWeight::BOLD)
                                .text_color(palette.text_primary)
                                .child("Plus écoutés"),
                        )
                        .child(
                            div()
                                .text_size(px(13.2 * scale))
                                .text_color(palette.text_secondary)
                                .child(subtitle),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .child(
                            primary_button(
                                "home-play-top",
                                Some("icons/play.svg"),
                                "Lancer",
                                palette,
                            )
                            .on_click(cx.listener(move |this, _, _, cx| {
                                cx.stop_propagation();
                                this.play_track(top_id, Some(top_queue.clone()));
                                cx.notify();
                            })),
                        )
                        .child(
                            glass_button(
                                "home-shuffle",
                                Some("icons/shuffle.svg"),
                                "Aléatoire",
                                palette,
                            )
                            .on_click(cx.listener(|this, _, _, cx| {
                                cx.stop_propagation();
                                this.settings.shuffle = true;
                                this.persist_settings();
                                this.next_track();
                                cx.notify();
                            })),
                        ),
                ),
        )
        // Carte Spotlight #1 (adaptative : horizontale bureau / verticale mobile)
        .child(
            glass_card(palette)
                .p(px(if is_mobile { 16.0 } else { 20.0 }))
                .flex()
                .when(is_mobile, |d| d.flex_col().items_center())
                .when(!is_mobile, |d| d.flex_row().items_center())
                .gap(px(if is_mobile { 14.0 } else { 22.0 }))
                .child(artwork_box(
                    top_track.artwork_path.as_ref(),
                    &top_track.album,
                    if is_mobile { 140.0 } else { 156.0 },
                    18.0,
                    palette,
                ))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .w_full()
                        .flex()
                        .flex_col()
                        .when(is_mobile, |d| d.items_center())
                        .gap(px(6.0))
                        .child(
                            div().flex().child(accent_badge(
                                format!("#1 le plus écouté · {} écoutes", top_track.play_count),
                                palette,
                            )),
                        )
                        .child(
                            div()
                                .max_w_full()
                                .text_size(px((if is_mobile { 19.0 } else { 23.0 }) * scale))
                                .font_weight(gpui::FontWeight::BOLD)
                                .text_color(palette.text_primary)
                                .truncate()
                                .child(top_track.title.clone()),
                        )
                        .child(
                            div()
                                .max_w_full()
                                .text_size(px(14.0 * scale))
                                .text_color(palette.text_secondary)
                                .truncate()
                                .child(format!("{} · {}", top_track.artist, top_track.album)),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .flex_wrap()
                                .gap(px(8.0))
                                .child(format_badge(top_track.specs_label(), palette))
                                .child(
                                    div()
                                        .text_size(px(12.2))
                                        .text_color(palette.text_muted)
                                        .child(format!("Durée {}", top_track.duration_formatted())),
                                ),
                        )
                        .child(
                            div()
                                .pt(px(6.0))
                                .flex()
                                .items_center()
                                .flex_wrap()
                                .gap(px(8.0))
                                .child(
                                    primary_button(
                                        "hero-play-btn",
                                        Some("icons/play.svg"),
                                        "Écouter",
                                        palette,
                                    )
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        cx.stop_propagation();
                                        this.play_track(top_id, Some(top_queue_hero.clone()));
                                        cx.notify();
                                    })),
                                )
                                .child(
                                    glass_button("hero-album-btn", None, "Voir l'album", palette)
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            cx.stop_propagation();
                                            this.navigate(ActiveView::AlbumDetail(
                                                top_album_key.clone(),
                                            ));
                                            cx.notify();
                                        })),
                                ),
                        ),
                ),
        )
        // Classement d'écoute
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(10.0))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .text_size(px(16.5 * scale))
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .text_color(palette.text_primary)
                                .child("Classement d'écoute"),
                        )
                        .when(!is_mobile, |d| {
                            d.child(
                                div()
                                    .text_size(px(12.2))
                                    .text_color(palette.text_muted)
                                    .child("Trié par nombre d'écoutes"),
                            )
                        }),
                )
                .child(render_track_list(
                    app,
                    &most_played[..most_played.len().min(20)],
                    TrackRowOptions {
                        show_rank: true,
                        playlist_id: None,
                        context_queue: top_queue_list,
                    },
                    layout,
                    palette,
                    cx,
                )),
        )
        // Albums rapides
        .when(!app.albums.is_empty(), |d| {
            d.child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(10.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_size(px(16.5 * scale))
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_color(palette.text_primary)
                                    .child("Vos albums"),
                            )
                            .child(
                                div()
                                    .id("home-see-all-albums")
                                    .px(px(8.0))
                                    .py(px(4.0))
                                    .rounded(px(8.0))
                                    .text_size(px(12.5))
                                    .font_weight(gpui::FontWeight::MEDIUM)
                                    .text_color(palette.text_secondary)
                                    .cursor_pointer()
                                    .hover(|s| s.text_color(palette.accent))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        cx.stop_propagation();
                                        this.navigate(ActiveView::Albums);
                                        cx.notify();
                                    }))
                                    .child("Tout voir"),
                            ),
                    )
                    .child(recent_albums_grid),
            )
        })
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
                .font_weight(gpui::FontWeight::BOLD)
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

    let matched_tracks: Vec<_> = app
        .tracks
        .iter()
        .filter(|t| {
            t.title.to_lowercase().contains(&q)
                || t.artist.to_lowercase().contains(&q)
                || t.album.to_lowercase().contains(&q)
                || t.format.to_lowercase().contains(&q)
        })
        .cloned()
        .collect();

    let matched_albums: Vec<_> = app
        .albums
        .iter()
        .filter(|a| a.title.to_lowercase().contains(&q) || a.artist.to_lowercase().contains(&q))
        .cloned()
        .collect();

    let total_secs: f64 = matched_tracks.iter().map(|t| t.duration_secs).sum();
    let queue: Vec<i64> = matched_tracks.iter().map(|t| t.id).collect();

    let mut albums_grid = div()
        .flex()
        .flex_wrap()
        .gap(px(if is_mobile { 12.0 } else { 16.0 }));
    for (idx, alb) in matched_albums.iter().enumerate() {
        albums_grid = albums_grid.child(render_album_card(alb, idx, layout, palette, scale, cx));
    }

    div()
        .flex()
        .flex_col()
        .gap(px(20.0))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(4.0))
                .child(
                    div()
                        .text_size(px(11.0))
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(palette.accent)
                        .child("RECHERCHE INSTANTANÉE"),
                )
                .child(
                    div()
                        .text_size(px((if is_mobile { 21.0 } else { 26.0 }) * scale))
                        .font_weight(gpui::FontWeight::BOLD)
                        .text_color(palette.text_primary)
                        .child(format!("« {} »", app.search_query)),
                )
                .child(
                    div()
                        .text_size(px(13.2))
                        .text_color(palette.text_secondary)
                        .child(format!(
                            "{} morceaux ({}) · {} albums",
                            matched_tracks.len(),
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
                    .gap(px(10.0))
                    .child(
                        div()
                            .text_size(px(16.0 * scale))
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(palette.text_primary)
                            .child("Albums"),
                    )
                    .child(albums_grid),
            )
        })
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(10.0))
                .child(
                    div()
                        .text_size(px(16.0 * scale))
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(palette.text_primary)
                        .child("Morceaux"),
                )
                .child(render_track_list(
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
                )),
        )
}
