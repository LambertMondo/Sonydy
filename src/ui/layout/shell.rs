use crate::app::{ActiveInput, ActiveView, SonydyApp};
use crate::assets::BRAND_FONT_FAMILY;
use crate::theme::{rgba_u8, Radii, ThemePalette};
use crate::ui::components::glass_panel::glass_elevated;
use crate::ui::components::modal::render_modals;
use crate::ui::layout::player_bar::{render_library_queue, render_player_bar};
use crate::ui::layout::sidebar::{
    render_mobile_bottom_nav, render_search_field, render_sidebar, SIDEBAR_WIDTH,
};
use crate::ui::layout::window_frame::{
    effective_window_rounding, inner_window_rounding, render_titlebar, wrap_in_window_frame,
    LayoutMode,
};
use crate::ui::views;
use crate::ui::views::home::VIRTUALIZE_THRESHOLD;
use gpui::{
    div, ease_out_quint, prelude::*, px, Animation, AnimationExt, Context, IntoElement, Window,
};
use std::time::Duration;

pub fn render_shell(
    app: &SonydyApp,
    window: &mut Window,
    cx: &mut Context<SonydyApp>,
) -> impl IntoElement {
    let player_palette = app.palette();
    let palette = if app.now_playing_open {
        player_palette
    } else {
        ThemePalette::resolve(&app.settings, None)
    };
    let vp = window.viewport_size();
    let viewport_w = f32::from(vp.width);
    let viewport_h = f32::from(vp.height);
    let layout = LayoutMode::from_width(vp.width);
    let eff_rounding = effective_window_rounding(window);
    let inner_r = inner_window_rounding(window);
    let csd_inset = if eff_rounding > 0.0 { 28.0 } else { 0.0 };
    let modal_layer = render_modals(app, layout, inner_r, &palette, cx);
    let toast_data = app
        .toast
        .as_ref()
        .map(|(m, _, undo)| (m.clone(), undo.is_some()));

    let is_mobile = layout == LayoutMode::Mobile;

    let content_body = if !app.settings.onboarding_complete {
        views::onboarding::view(app, &palette, window, cx).into_any_element()
    } else if app.now_playing_open && is_mobile {
        // Sur Mobile (< 600 px), pas de rail gauche : lecteur immersif plein cadre sous la barre haute
        let stage_w = (viewport_w - csd_inset).max(320.0);
        let stage_h = (viewport_h - csd_inset - 40.0).max(360.0);
        views::now_playing::render_now_playing_view(
            app, layout, stage_w, stage_h, inner_r, &palette, cx,
        )
        .into_any_element()
    } else {
        let is_wide = layout.is_wide();
        let is_collapsed_rail = layout == LayoutMode::Tablet
            || (layout.is_desktop_like() && (app.sidebar_collapsed || app.now_playing_open));
        let on_settings_page =
            app.active_view == ActiveView::Settings && app.search_query.trim().is_empty();
        let pad_x = match layout {
            LayoutMode::Wide => 24.0,
            LayoutMode::Desktop => 28.0,
            LayoutMode::Tablet => 20.0,
            LayoutMode::Mobile => 16.0,
        };
        let sidebar_w = if is_mobile || is_wide {
            0.0
        } else if is_collapsed_rail {
            68.0
        } else {
            SIDEBAR_WIDTH
        };
        let frame_right_inset = if is_mobile {
            0.0
        } else if is_wide {
            34.
        } else {
            10.
        };
        let side_player = is_wide && !on_settings_page && !app.now_playing_open;
        let queue_open = app.library_queue_open && !side_player && !on_settings_page;
        let panel_width = if side_player {
            (viewport_w * 0.29 + 14.).clamp(332.0, 454.0)
        } else {
            0.0
        };
        let pane_width_px =
            (viewport_w - csd_inset - sidebar_w - frame_right_inset - panel_width).max(320.0);
        let content_max_w = if is_wide { 1240.0 } else { 1020.0 };
        let content_width_px = (pane_width_px - pad_x * 2.0).clamp(280.0, content_max_w);
        app.table_width.set(content_width_px);

        let frame_chrome_bg = palette.sidebar_bg;

        // Mode Desktop / Tablette / Grand écran : lecteur ouvert DANS le shell à côté du rail replié 68 px
        // → [Rail fermé 68px | Lecteur ouvert (1 seul fond mono-couleur sans parasites) | File flottante]
        // Rayon concentrique exact : fenêtre 20 px − gouttière 8 px = panneau incrusté 12 px.
        if app.now_playing_open {
            let np_stage_w = (viewport_w - csd_inset - sidebar_w - frame_right_inset).max(320.0);
            let np_stage_h = (viewport_h - csd_inset - if is_wide { 84. } else { 50. }).max(360.0);
            let inset_pane_r = Radii::CARD;

            div()
                .relative()
                .flex_1()
                .min_h_0()
                .w_full()
                .rounded_b(px(inner_r))
                .bg(frame_chrome_bg)
                .pr(px(8.0))
                .pb(px(8.0))
                .flex()
                .flex_row()
                .when(!is_wide, |d| {
                    d.child(render_sidebar(app, layout, inner_r, &palette, cx))
                })
                .when(is_wide, |d| d.px(px(16.)).pb(px(16.)))
                .child(
                    div()
                        .relative()
                        .flex_1()
                        .min_w_0()
                        .h_full()
                        .overflow_hidden()
                        .rounded(px(inset_pane_r))
                        .bg(if (app.lyrics.open && np_stage_w < 920.) || app.halo.textures.is_none() {
                            palette.now_playing_background(0.)
                        } else {
                            palette.surface.into()
                        })
                        .flex()
                        .flex_col()
                        .child(views::now_playing::render_now_playing_view(
                            app,
                            layout,
                            np_stage_w,
                            np_stage_h,
                            inset_pane_r,
                            &palette,
                            cx,
                        )),
                )
                .into_any_element()
        } else {
            let mobile_search_active =
                is_mobile && (app.mobile_search_open || !app.search_query.trim().is_empty());
            let show_player_bar = !side_player && !mobile_search_active && !on_settings_page;
            let bottom_scroll_clearance = match (is_mobile, show_player_bar) {
                (true, true) => 166.0,
                (true, false) => 88.0,
                (false, true) => 108.0,
                _ => 16.0,
            };

            app.library_view.update(cx, |view, _| {
                view.params = Some(LibraryParams {
                    layout,
                    pad_x,
                    content_width_px,
                    content_max_w,
                    bottom_scroll_clearance,
                    palette,
                });
            });
            let body_slot = gpui::AnyView::from(app.library_view.clone())
                .cached(gpui::StyleRefinement::default().size_full());

            // Fond de la zone de contenu : aplat 100 % propre (papier teinté WCAG en clair,
            // noir OLED ou ardoise en sombre), zéro empilement de calques -> bordures nettes.
            let content_pane_bg = if is_wide {
                palette.surface
            } else {
                palette.window_bg
            };

            div()
                .relative()
                .flex_1()
                .min_h_0()
                .w_full()
                .when(!is_mobile, |d| {
                    d.rounded_b(px(inner_r))
                        .bg(frame_chrome_bg)
                        .pr(px(8.0))
                        .pb(px(8.0))
                })
                .flex()
                .flex_row()
                .when(is_wide, |d| d.px(px(16.)).pb(px(16.)))
                .when(!is_mobile && !is_wide, |d| {
                    d.child(render_sidebar(app, layout, inner_r, &palette, cx))
                })
                .when(side_player, |d| {
                    d.child(
                        div()
                            .w(px(panel_width))
                            .pr(px(14.0))
                            .h_full()
                            .flex_shrink_0()
                            .child(render_library_queue(
                                app,
                                Some(viewport_h - csd_inset - 84.),
                                &player_palette,
                                cx,
                            )),
                    )
                })
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .h_full()
                        .overflow_hidden()
                        .when(!is_mobile, |d| {
                            d.rounded(px(if is_wide { 20. } else { Radii::CARD }))
                                .border_1()
                                .border_r(px(0.5))
                                .border_b(px(0.5))
                                .border_color(palette.border_strong)
                        })
                        .when(is_mobile, |d| d.rounded_b(px(inner_r)))
                        .bg(content_pane_bg)
                        .flex()
                        .flex_col()
                        // En mode rail replié (Tablette ou Desktop replié), afficher le champ de recherche
                        // en haut uniquement quand la recherche est activée ; sur Mobile, c'est le rond loupe bas !
                        .when(
                            !is_mobile
                                && !is_wide
                                && is_collapsed_rail
                                && (app.active_input == ActiveInput::Search
                                    || !app.search_query.is_empty()),
                            |d| {
                                d.child(
                                    div()
                                        .px(px(pad_x))
                                        .pt(px(12.0))
                                        .pb(px(4.0))
                                        .child(render_search_field(app, &palette, true, cx))
                                        .with_animation(
                                            ("rail-search-appear", app.search_anim_epoch),
                                            Animation::new(Duration::from_millis(220))
                                                .with_easing(ease_out_quint()),
                                            move |el, t| {
                                                el.opacity(0.15 + 0.85 * t)
                                                    .pt(px(12.0 * t))
                                                    .pr(px(pad_x + (1.0 - t) * 120.0))
                                            },
                                        ),
                                )
                            },
                        )
                        .child(
                            div()
                                .relative()
                                .flex_1()
                                .min_h_0()
                                .w_full()
                                .overflow_hidden()
                                .flex()
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .min_h_0()
                                        .overflow_hidden()
                                        .child(body_slot),
                                )
                                .when(show_player_bar || is_mobile, |d| {
                                    d.child(
                                        div()
                                            .absolute()
                                            .bottom_0()
                                            .left_0()
                                            .right_0()
                                            .flex()
                                            .flex_col()
                                            .when(show_player_bar, |d| {
                                                d.child(render_player_bar(
                                                    app,
                                                    layout,
                                                    pane_width_px,
                                                    &player_palette,
                                                    cx,
                                                ))
                                            })
                                            .when(is_mobile, |d| {
                                                d.child(render_mobile_bottom_nav(
                                                    app,
                                                    &player_palette,
                                                    cx,
                                                ))
                                            }),
                                    )
                                })
                                .when(queue_open, |d| {
                                    d.child(
                                        div()
                                            .id("library-queue-backdrop")
                                            .absolute()
                                            .inset_0()
                                            .occlude()
                                            .bg(rgba_u8(0, 0, 0, 0.36))
                                            .flex()
                                            .flex_col()
                                            .justify_end()
                                            .items_center()
                                            .p(px(8.0))
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                cx.stop_propagation();
                                                this.library_queue_open = false;
                                                cx.notify();
                                            }))
                                            .child(
                                                div()
                                                    .w_full()
                                                    .max_w(px(440.0))
                                                    .h(gpui::relative(0.86))
                                                    .child(render_library_queue(
                                                        app, None, &palette, cx,
                                                    )),
                                            ),
                                    )
                                }),
                        ),
                )
                .into_any_element()
        }
    };

    let root_bg = if app.now_playing_open && is_mobile {
        palette.now_playing_background(app.visual_beat)
    } else {
        palette.window_bg.into()
    };

    let inner_root = div()
        .image_cache(app.image_cache.clone())
        .id("sonydy-root")
        .relative()
        .size_full()
        .rounded(px(inner_r))
        .bg(root_bg)
        .font_family(BRAND_FONT_FAMILY)
        .flex()
        .flex_col()
        .text_color(palette.text_primary)
        .track_focus(&app.focus_handle)
        .on_key_down(cx.listener(SonydyApp::handle_key_down))
        .on_click(cx.listener(|this, _, window, cx| {
            this.focus_handle.focus(window);
            if matches!(
                this.active_input,
                ActiveInput::Search | ActiveInput::QueueSearch
            ) {
                this.active_input = ActiveInput::None;
                if this.search_query.is_empty() {
                    this.mobile_search_open = false;
                }
                cx.notify();
            }
        }))
        .when(
            is_mobile
                && app.now_playing_open
                && !app.lyrics.open
                && app.settings.ambient_glow
                && app.halo.textures.is_some(),
            |d| {
                d.child(crate::ui::components::artwork::backdrop(
                    app, &palette, inner_r, true,
                ))
            },
        )
        // Le voile couvre les commandes puis se fond dans la pochette sans trait horizontal.
        .when(is_mobile && app.now_playing_open, |d| {
            d.child(
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .right_0()
                    .h(px(112.))
                    .rounded_t(px(inner_r))
                    .bg(gpui::linear_gradient(
                        180.,
                        gpui::linear_color_stop(palette.surface.opacity(0.90), 0.34),
                        gpui::linear_color_stop(palette.surface.opacity(0.), 1.),
                    )),
            )
        })
        .child(render_titlebar(
            app,
            layout,
            viewport_w - csd_inset,
            inner_r,
            &palette,
            cx,
        ))
        .child(content_body)
        .when_some(modal_layer, |d, modal| d.child(modal))
        // Toast discret : apparition fluide, clic pour fermer, bouton « Annuler » si réversible
        .when_some(toast_data, |d, (msg, has_undo)| {
            let undo_hover = palette.accent_soft;
            d.child(
                div()
                    .id("sonydy-toast")
                    .absolute()
                    .top(px(52.0))
                    .right(px(16.0))
                    .max_w(px(440.0))
                    .cursor_pointer()
                    .on_click(cx.listener(|this, _, _, cx| {
                        cx.stop_propagation();
                        this.toast = None;
                        cx.notify();
                    }))
                    .child(
                        glass_elevated(&palette)
                            .px(px(15.0))
                            .py(px(9.0))
                            .rounded(px(Radii::PANEL))
                            .border_color(palette.tinted_border)
                            .flex()
                            .items_center()
                            .gap(px(12.0))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .text_size(px(12.8))
                                    .font_weight(gpui::FontWeight::MEDIUM)
                                    .text_color(palette.text_primary)
                                    .child(msg),
                            )
                            .when(has_undo, |d| {
                                d.child(
                                    div()
                                        .id("sonydy-toast-undo")
                                        .flex_shrink_0()
                                        .px(px(10.0))
                                        .py(px(4.0))
                                        .rounded(px(Radii::PILL))
                                        .bg(palette.tinted_bg)
                                        .border_1()
                                        .border_color(palette.tinted_border)
                                        .text_size(px(12.0))
                                        .font_weight(gpui::FontWeight::SEMIBOLD)
                                        .text_color(palette.accent)
                                        .cursor_pointer()
                                        .hover(move |s| s.bg(undo_hover))
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            cx.stop_propagation();
                                            this.trigger_undo();
                                            cx.notify();
                                        }))
                                        .child(crate::i18n::tr("Annuler", "Cancel")),
                                )
                            })
                            .with_animation(
                                ("toast-appear", app.toast_anim_epoch),
                                Animation::new(Duration::from_millis(190))
                                    .with_easing(ease_out_quint()),
                                |el, t| el.opacity(0.15 + 0.85 * t).mt(px((1.0 - t) * -10.0)),
                            ),
                    ),
            )
        });

    wrap_in_window_frame(inner_root, &palette, window)
}

// Les pulsations du lecteur ne doivent pas reconstruire les rangées de la bibliothèque.
pub struct LibraryView {
    parent: gpui::WeakEntity<SonydyApp>,
    params: Option<LibraryParams>,
}

#[derive(Clone, Copy)]
struct LibraryParams {
    layout: LayoutMode,
    pad_x: f32,
    content_width_px: f32,
    content_max_w: f32,
    bottom_scroll_clearance: f32,
    palette: ThemePalette,
}

impl LibraryView {
    pub fn new(parent: gpui::WeakEntity<SonydyApp>) -> Self {
        Self {
            parent,
            params: None,
        }
    }
}

impl gpui::Render for LibraryView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let LibraryParams {
            layout,
            pad_x,
            content_width_px,
            content_max_w,
            bottom_scroll_clearance,
            palette,
        } = self.params.expect("Dimensions de la bibliothèque");
        let is_mobile = layout == LayoutMode::Mobile;
        self.parent
            .update(cx, |app, cx| {
                app.image_cache
                    .update(cx, |cache, cx| cache.begin_frame(window, cx));
                let is_home_scrollable = app.search_query.trim().is_empty()
                    && matches!(app.active_view, ActiveView::Home | ActiveView::MostPlayed)
                    && !app.tracks.is_empty();

                let is_virtualized_view = if !app.search_query.trim().is_empty() {
                    if app.search_filter != crate::app::SearchFilter::Tracks {
                        false
                    } else {
                        let q = app.search_query.trim().to_lowercase();
                        let count = app
                            .tracks
                            .iter()
                            .filter(|t| {
                                t.title.to_lowercase().contains(&q)
                                    || t.artist.to_lowercase().contains(&q)
                                    || t.album.to_lowercase().contains(&q)
                                    || t.format.to_lowercase().contains(&q)
                            })
                            .take(VIRTUALIZE_THRESHOLD + 1)
                            .count();
                        count > VIRTUALIZE_THRESHOLD
                    }
                } else {
                    match app.active_view {
                        ActiveView::Home | ActiveView::MostPlayed => !app.tracks.is_empty(),
                        ActiveView::Albums => !app.albums.is_empty(),
                        ActiveView::Favorites => {
                            app.tracks.iter().filter(|t| t.is_favorite).count()
                                > VIRTUALIZE_THRESHOLD
                        }
                        _ => false,
                    }
                };

                let base_pt = if is_mobile { 14.0 } else { 22.0 };

                let active_content = if !app.search_query.trim().is_empty() {
                    views::home::render_search_view(app, layout, content_width_px, &palette, cx)
                        .into_any_element()
                } else {
                    match &app.active_view {
                        ActiveView::Home => views::home::render_home_view(
                            app,
                            layout,
                            base_pt,
                            content_width_px,
                            bottom_scroll_clearance,
                            &palette,
                            cx,
                        )
                        .into_any_element(),
                        ActiveView::MostPlayed => views::home::render_most_played_view(
                            app,
                            layout,
                            base_pt,
                            bottom_scroll_clearance,
                            &palette,
                            cx,
                        )
                        .into_any_element(),
                        ActiveView::Albums => views::albums::render_albums_view(
                            app,
                            layout,
                            content_width_px,
                            &palette,
                            cx,
                        )
                        .into_any_element(),
                        ActiveView::AlbumDetail(key) => {
                            views::albums::render_album_detail_view(app, key, layout, &palette, cx)
                                .into_any_element()
                        }
                        ActiveView::Favorites => {
                            views::favorites::render_favorites_view(app, layout, &palette, cx)
                                .into_any_element()
                        }
                        ActiveView::Playlists => views::playlists::render_playlists_view(
                            app,
                            layout,
                            content_width_px,
                            &palette,
                            cx,
                        )
                        .into_any_element(),
                        ActiveView::PlaylistDetail(id) => {
                            views::playlists::render_playlist_detail_view(
                                app, *id, layout, &palette, cx,
                            )
                            .into_any_element()
                        }
                        ActiveView::Settings => {
                            views::settings::render_settings_view(app, layout, &palette, cx)
                                .into_any_element()
                        }
                    }
                };

                let page_anim_key = app.page_anim_epoch;
                let outer_top_pad = if is_home_scrollable { 0.0 } else { base_pt };

                let body_slot = if is_virtualized_view {
                    div()
                        .size_full()
                        .px(px(pad_x))
                        .pt(px(outer_top_pad))
                        .pb_0()
                        .flex()
                        .flex_col()
                        .child(
                            div()
                                .flex_1()
                                .min_h_0()
                                .w_full()
                                .max_w(px(content_max_w))
                                .mx_auto()
                                .flex()
                                .flex_col()
                                .child(active_content),
                        )
                        .with_animation(
                            ("page-enter-v", page_anim_key),
                            Animation::new(Duration::from_millis(220))
                                .with_easing(ease_out_quint()),
                            move |el, t| {
                                el.opacity(0.22 + 0.78 * t)
                                    .pt(px(outer_top_pad + (1.0 - t) * 10.0))
                            },
                        )
                        .into_any_element()
                } else {
                    div()
                        .id("main-view-scroll")
                        .size_full()
                        .overflow_y_scroll()
                        .px(px(pad_x))
                        .pt(px(base_pt))
                        .pb_0()
                        .child(
                            div()
                                .w_full()
                                .max_w(px(content_max_w))
                                .mx_auto()
                                .pb(px(bottom_scroll_clearance))
                                .child(active_content)
                                .with_animation(
                                    ("page-enter-s", page_anim_key),
                                    Animation::new(Duration::from_millis(220))
                                        .with_easing(ease_out_quint()),
                                    |el, t| el.opacity(0.22 + 0.78 * t).pt(px((1.0 - t) * 10.0)),
                                ),
                        )
                        .into_any_element()
                };

                body_slot
            })
            .expect("Fenêtre Sonydy active")
    }
}
