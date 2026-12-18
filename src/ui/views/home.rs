use crate::app::{alpha_bucket, ActiveView, SearchFilter, SonydyApp};
use crate::audio::SUPPORTED_FORMAT_BADGES;
use crate::models::track::format_total_minutes;
use crate::models::AllTracksSort;
use crate::theme::{rgba_u8, Radii, ThemePalette};
use crate::ui::components::album_card::render_album_card;
use crate::ui::components::artwork::artwork_box;
use crate::ui::components::button::{
    glass_button, icon_button, icon_svg, primary_button, sonydy_brand_mark, tinted_button,
};
use crate::ui::components::glass_panel::{format_badge, glass_card};
use crate::ui::components::track_row::{
    ellipsized_track_title, render_single_track_row, render_track_list, render_track_table_header,
    render_virtualized_track_list, TrackRowOptions,
};
use crate::ui::layout::LayoutMode;
use gpui::{
    canvas, div, ease_out_quint, list, point, prelude::*, px, Animation, AnimationExt, Bounds,
    BoxShadow, Context, IntoElement, ListOffset, MouseButton, MouseDownEvent, MouseMoveEvent,
};
use std::cell::Cell;
use std::rc::Rc;
use std::time::{Duration, Instant};

/// Seuil au-delà duquel Favoris / Recherche basculent en `uniform_list` virtualisée pleine hauteur.
pub const VIRTUALIZE_THRESHOLD: usize = 100;

const ALPHA_ASC_LETTERS: [char; 27] = [
    '#', 'A', 'B', 'C', 'D', 'E', 'F', 'G', 'H', 'I', 'J', 'K', 'L', 'M', 'N', 'O', 'P', 'Q', 'R',
    'S', 'T', 'U', 'V', 'W', 'X', 'Y', 'Z',
];

/// Vue Accueil (« Tous les morceaux ») entièrement scrollable (`gpui::list`) :
/// - Slot 0 : en-tête épuré (Bureau : Tout lire + Aléatoire ; Mobile : 2 ronds blancs `[★]` et `[🔀]`)
/// - Slot 1 (Bureau / Tablette) : bandeau compact « Reprendre l'écoute » (4 morceaux récents distincts)
/// - En-tête du tableau triable `[ # | Nom ↑/↓ | Artiste | Lecture ↑/↓ | Durée ↑/↓ ]`
/// - Lignes du tableau virtualisées + rail de navigation alphabétique `# A–Z` interactif à droite.
pub fn render_home_view(
    app: &SonydyApp,
    layout: LayoutMode,
    top_pad: f32,
    content_width: f32,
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
        match layout {
            LayoutMode::Mobile | LayoutMode::Wide => 0,
            _ if content_width >= 850.0 => 4,
            _ if content_width >= 600.0 => 3,
            _ => 2,
        },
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
        0,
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
    resume_count: usize,
    layout: LayoutMode,
    top_pad: f32,
    bottom_clearance: f32,
    palette: &ThemePalette,
    cx: &mut Context<SonydyApp>,
) -> gpui::AnyElement {
    let track_count = active_ids.len();
    let is_empty_played = is_popular && track_count == 0;
    let show_resume_strip = resume_count > 0;
    let resume_offset = usize::from(show_resume_strip);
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
    let layout_tag = ((layout as u8) << 3) | resume_count as u8;
    let sig = (total_slots, view_tag, sort_tag, layout_tag);
    if app.home_list_sig.get() != sig {
        app.home_list_sig.set(sig);
        app.home_list_state.reset(total_slots);
    }

    let show_alpha_rail =
        sortable && !is_empty_played && track_count > 10 && app.settings.all_tracks_sort.is_alpha();

    let opts = TrackRowOptions {
        show_rank: is_popular,
        playlist_id: None,
        context_queue: Rc::clone(&active_ids),
    };
    let palette_copy = *palette;
    let sep_color = palette.border.opacity(0.65);
    let view_entity = cx.entity().clone();
    let list_ids = Rc::clone(&active_ids);

    let list_el = list(app.home_list_state.clone(), move |slot, _window, cx| {
        view_entity.update(cx, |this, cx| {
            // Slot 0 : En-tête de vue scrollable
            if slot == 0 {
                return render_view_header(
                    this,
                    is_popular,
                    layout,
                    top_pad,
                    Rc::clone(&list_ids),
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
                                    .child(crate::i18n::tr("Aucun morceau écouté pour l'instant", "No tracks played yet")),
                            )
                            .child(
                                div()
                                    .text_size(px(13.0))
                                    .text_color(palette_copy.text_secondary)
                                    .child(
                                        crate::i18n::tr("Lancez un morceau : vos titres populaires apparaîtront ici.", "Start playing music to see your most played tracks here."),
                                    ),
                            ),
                    )
                    .into_any_element();
            }

            // Slot optionnel : Bandeau compact « Reprendre l'écoute » (morceaux récents distincts)
            if show_resume_strip && slot == 1 {
                return render_quick_resume_strip(this, resume_count, &palette_copy, cx)
                    .into_any_element();
            }

            // En-tête des colonnes du tableau (cliquable pour trier Nom / Lecture / Durée)
            if slot == table_header_slot {
                return div()
                    .w_full()
                    .bg(palette_copy.surface)
                    .when(!layout.is_wide(),|d|d.border_t_1().border_l_1().border_r_1())
                    .border_color(palette_copy.border)
                    .rounded_t(px(Radii::CARD))
                    .px(px(6.0))
                    .pt(px(2.0))
                    .child(render_track_table_header(
                        this,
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
            let Some(&tid) = list_ids.get(idx) else {
                return div().w_full().into_any_element();
            };
            let Some(track) = this.track_by_id(tid) else {
                return div().w_full().into_any_element();
            };

            let is_last = idx + 1 == track_count;

            div()
                .w_full()
                .bg(palette_copy.surface)
                .when(!layout.is_wide(),|d|d.border_l_1().border_r_1())
                .when(is_last && !layout.is_wide(), |d| {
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
                            track,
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
    .min_w_0()
    .h_full();

    if !show_alpha_rail {
        return list_el.w_full().into_any_element();
    }

    // Rail alphabétique interactif (# A..Z en ordre ascendant, Z..A # en ordre descendant) :
    // - Cliquer ou glisser sur une lettre saute immédiatement au 1er morceau de cette lettre.
    // - Pendant le défilement (molette ou glisser), la lettre courante se met en évidence.
    // - Dès qu'on relâche / arrête de scroller, la mise en évidence s'efface proprement.
    let alpha_rail = render_alphabet_scroll_rail(
        app,
        &active_ids,
        first_row_slot,
        layout,
        top_pad,
        bottom_clearance,
        palette,
        cx,
    );

    div()
        .id("home-table-with-alpha")
        .relative()
        .flex_1()
        .min_h_0()
        .w_full()
        .flex()
        .flex_row()
        .gap(px(if layout == LayoutMode::Mobile {
            4.0
        } else {
            8.0
        }))
        .on_scroll_wheel(cx.listener(|this, _, _, cx| {
            this.home_scroll_active_until = Some(Instant::now() + Duration::from_millis(650));
            cx.notify();
        }))
        .on_mouse_up(
            MouseButton::Left,
            cx.listener(|this, _, _, cx| {
                if this.home_alpha_dragging {
                    this.home_alpha_dragging = false;
                    this.home_alpha_active_letter = None;
                    cx.notify();
                }
            }),
        )
        .child(list_el)
        .child(alpha_rail)
        .into_any_element()
}

/// Construit le rail de scroll alphabétique `# A..Z` à droite de la liste des morceaux.
#[allow(clippy::too_many_arguments)]
fn render_alphabet_scroll_rail(
    app: &SonydyApp,
    active_ids: &[i64],
    first_row_slot: usize,
    layout: LayoutMode,
    top_pad: f32,
    bottom_clearance: f32,
    palette: &ThemePalette,
    cx: &mut Context<SonydyApp>,
) -> gpui::Div {
    let is_desc = app.settings.all_tracks_sort == AllTracksSort::AlphaDesc;
    let is_mobile = layout == LayoutMode::Mobile;

    let mut letters: Vec<char> = ALPHA_ASC_LETTERS.to_vec();
    if is_desc {
        letters.reverse();
    }

    // Associe chaque lettre à l'index du PREMIER morceau correspondant dans `active_ids`
    let mut first_index_by_letter: [Option<usize>; 27] = [None; 27];
    for (idx, &tid) in active_ids.iter().enumerate() {
        if let Some(t) = app.track_by_id(tid) {
            let b = alpha_bucket(&t.title);
            let slot = letter_to_slot(b);
            if first_index_by_letter[slot].is_none() {
                first_index_by_letter[slot] = Some(idx);
            }
        }
    }

    // Détermine la lettre mise en évidence UNIQUEMENT pendant un clic/glisser ou un scroll actif
    let wheel_active = app
        .home_scroll_active_until
        .is_some_and(|until| Instant::now() < until);
    let highlighted_letter: Option<char> = if app.home_alpha_dragging {
        app.home_alpha_active_letter
    } else if wheel_active {
        let top_slot = app.home_list_state.logical_scroll_top().item_ix;
        let track_idx = top_slot
            .saturating_sub(first_row_slot)
            .min(active_ids.len().saturating_sub(1));
        active_ids
            .get(track_idx)
            .and_then(|&tid| app.track_by_id(tid))
            .map(|t| alpha_bucket(&t.title))
    } else {
        None
    };

    // Fonction de résolution d'une lettre -> index de piste cible (avec repli sur la lettre
    // peuplée la plus proche afin qu'un glisser fluide ne reste jamais bloqué sur une lettre vide)
    let letters_rc = Rc::new(letters.clone());
    let resolve_target = move |pos_in_rail: usize| -> (char, Option<usize>) {
        let ch = letters_rc[pos_in_rail];
        if let Some(i) = first_index_by_letter[letter_to_slot(ch)] {
            return (ch, Some(i));
        }
        for delta in 1..letters_rc.len() {
            if pos_in_rail + delta < letters_rc.len() {
                let c_next = letters_rc[pos_in_rail + delta];
                if let Some(i) = first_index_by_letter[letter_to_slot(c_next)] {
                    return (ch, Some(i));
                }
            }
            if pos_in_rail >= delta {
                let c_prev = letters_rc[pos_in_rail - delta];
                if let Some(i) = first_index_by_letter[letter_to_slot(c_prev)] {
                    return (ch, Some(i));
                }
            }
        }
        (ch, None)
    };

    let rail_bounds_cell: Rc<Cell<Bounds<gpui::Pixels>>> = Rc::new(Cell::new(Bounds::default()));
    let bounds_for_canvas = Rc::clone(&rail_bounds_cell);
    let bounds_for_down = Rc::clone(&rail_bounds_cell);
    let bounds_for_move = Rc::clone(&rail_bounds_cell);

    let resolve_down = resolve_target.clone();
    let resolve_move = resolve_target;
    let letter_count = letters.len();

    let rail_w = if is_mobile { 18.0 } else { 22.0 };
    let rail_pb = (bottom_clearance - 6.0).max(16.0);
    let rail_pt = (top_pad + 6.0).max(10.0);

    let mut letter_col = div()
        .relative()
        .w(px(rail_w))
        .h_full()
        .py(px(4.0))
        .rounded(px(Radii::PILL))
        .bg(if highlighted_letter.is_some() {
            palette.surface_subtle.opacity(0.92)
        } else {
            palette.surface_subtle.opacity(0.45)
        })
        .border_1()
        .border_color(if highlighted_letter.is_some() {
            palette.border_strong
        } else {
            palette.border.opacity(0.55)
        })
        .flex()
        .flex_col()
        .items_center()
        .justify_between();

    for ch in &letters {
        let is_hl = highlighted_letter == Some(*ch);
        let has_tracks = first_index_by_letter[letter_to_slot(*ch)].is_some();
        letter_col = letter_col.child(
            div()
                .flex_1()
                .w_full()
                .flex()
                .items_center()
                .justify_center()
                .child(
                    div()
                        .w(px(if is_hl { rail_w - 2.0 } else { rail_w - 4.0 }))
                        .h(px(if is_hl { 16.0 } else { 13.0 }))
                        .rounded(px(Radii::PILL))
                        .when(is_hl, |d| d.bg(palette.accent))
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_size(px(if is_hl {
                            10.2
                        } else if is_mobile {
                            8.8
                        } else {
                            9.6
                        }))
                        .font_weight(if is_hl {
                            gpui::FontWeight::EXTRA_BOLD
                        } else if has_tracks {
                            gpui::FontWeight::SEMIBOLD
                        } else {
                            gpui::FontWeight::NORMAL
                        })
                        .text_color(if is_hl {
                            palette.accent_contrast
                        } else if has_tracks {
                            palette.text_secondary
                        } else {
                            palette.text_muted.opacity(0.40)
                        })
                        .child(ch.to_string()),
                ),
        );
    }

    // Pastille loupe flottante positionnée à hauteur exacte de la lettre active (disparaît dès le relâchement)
    let loupe_badge = highlighted_letter.map(|ch| {
        let pos_idx = letters.iter().position(|&c| c == ch).unwrap_or(0);
        let ratio =
            (pos_idx as f32 / (letter_count.saturating_sub(1).max(1) as f32)).clamp(0.04, 0.90);
        let mut badge = div()
            .absolute()
            .right(px(rail_w + 10.0))
            .top(gpui::relative(ratio))
            .mt(px(-12.0))
            .size(px(36.0))
            .rounded(px(Radii::CARD))
            .bg(palette.accent)
            .flex()
            .items_center()
            .justify_center()
            .text_size(px(16.0))
            .font_weight(gpui::FontWeight::EXTRA_BOLD)
            .text_color(palette.accent_contrast)
            .child(ch.to_string());
        if !palette.no_shadows {
            badge = badge.shadow(vec![BoxShadow {
                color: palette.shadow_color,
                offset: point(px(0.0), px(4.0)),
                blur_radius: px(12.0),
                spread_radius: px(0.0),
            }]);
        }
        badge
    });

    div()
        .relative()
        .w(px(rail_w))
        .h_full()
        .flex_shrink_0()
        .pt(px(rail_pt))
        .pb(px(rail_pb))
        .child(
            div()
                .id("home-alpha-rail")
                .relative()
                .size_full()
                .cursor_pointer()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, ev: &MouseDownEvent, _window, cx| {
                        cx.stop_propagation();
                        let b = bounds_for_down.get();
                        let h = f32::from(b.size.height);
                        if h > 10.0 {
                            let ratio = ((f32::from(ev.position.y) - f32::from(b.origin.y)) / h)
                                .clamp(0.0, 0.9999);
                            let idx = (ratio * letter_count as f32) as usize;
                            let (ch, target) = resolve_down(idx.min(letter_count - 1));
                            this.home_alpha_dragging = true;
                            this.home_alpha_active_letter = Some(ch);
                            if let Some(track_idx) = target {
                                this.home_list_state.scroll_to(ListOffset {
                                    item_ix: first_row_slot + track_idx,
                                    offset_in_item: px(0.0),
                                });
                            }
                            cx.notify();
                        }
                    }),
                )
                .on_mouse_move(cx.listener(move |this, ev: &MouseMoveEvent, _window, cx| {
                    if ev.pressed_button == Some(MouseButton::Left) && this.home_alpha_dragging {
                        let b = bounds_for_move.get();
                        let h = f32::from(b.size.height);
                        if h > 10.0 {
                            let ratio = ((f32::from(ev.position.y) - f32::from(b.origin.y)) / h)
                                .clamp(0.0, 0.9999);
                            let idx = (ratio * letter_count as f32) as usize;
                            let (ch, target) = resolve_move(idx.min(letter_count - 1));
                            if this.home_alpha_active_letter != Some(ch) {
                                this.home_alpha_active_letter = Some(ch);
                                if let Some(track_idx) = target {
                                    this.home_list_state.scroll_to(ListOffset {
                                        item_ix: first_row_slot + track_idx,
                                        offset_in_item: px(0.0),
                                    });
                                }
                                cx.notify();
                            }
                        }
                    } else if this.home_alpha_dragging {
                        this.home_alpha_dragging = false;
                        this.home_alpha_active_letter = None;
                        cx.notify();
                    }
                }))
                .on_mouse_up(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        if this.home_alpha_dragging {
                            this.home_alpha_dragging = false;
                            this.home_alpha_active_letter = None;
                            cx.notify();
                        }
                    }),
                )
                .child(letter_col)
                // Canvas transparent capturant la géométrie exacte du rail pour le clic / glisser
                .child(
                    canvas(
                        move |bounds, _window, _cx| {
                            bounds_for_canvas.set(bounds);
                        },
                        |_bounds, _, _window, _cx| {},
                    )
                    .absolute()
                    .inset_0(),
                )
                .when_some(loupe_badge, |d, badge| d.child(badge)),
        )
}

fn letter_to_slot(ch: char) -> usize {
    if ch.is_ascii_uppercase() {
        1 + (ch as u8 - b'A') as usize
    } else {
        0
    }
}

/// Bandeau compact « Reprendre l'écoute » : jusqu'à 4 morceaux récents distincts (identifiés
/// strictement par `track.id` afin d'éviter toute confusion entre deux titres du même dossier).
fn render_quick_resume_strip(
    app: &SonydyApp,
    limit: usize,
    palette: &ThemePalette,
    cx: &mut Context<SonydyApp>,
) -> impl IntoElement {
    let recent = app.recent_tracks(limit);
    let current_track_id = app.current_track_id;
    let is_playing = app.playback.is_playing;
    let hover_border = palette.border_hover;
    let link_hover = palette.surface_hover;
    let scale = app.font_scale();

    let mut row = div().w_full().flex().items_center().gap(px(10.0));
    for (idx, track) in recent.enumerate() {
        let tid = track.id;
        let is_cur = current_track_id == Some(tid);
        let is_playing_this = is_cur && is_playing;
        let play_icon = if is_playing_this {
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
            .bg(if is_cur {
                palette.accent_soft
            } else {
                palette.surface
            })
            .border_1()
            .border_color(if is_cur {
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
                if this.current_track_id == Some(tid) && this.playback.track_id == Some(tid) {
                    this.toggle_play();
                } else {
                    let queue = this.all_track_ids.clone();
                    this.play_track_with_context(tid, Some(queue), crate::i18n::tr("Depuis « Reprendre l'écoute »", "From Jump back in"));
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
            tile.child(
                // Pochette avec pastille Play/Pause centrée dessus (au survol ou si ce morceau exact joue)
                // -> libère 100 % de la largeur droite pour le titre et l'artiste sans troncature !
                div()
                    .relative()
                    .flex_shrink_0()
                    .child(artwork_box(
                        track.artwork_path.as_ref(),
                        &track.album,
                        44.0,
                        Radii::CONTROL,
                        palette,
                    ))
                    .child(
                        div()
                            .absolute()
                            .inset_0()
                            .rounded(px(Radii::CONTROL))
                            .bg(rgba_u8(16, 14, 18, 0.42))
                            .when(!is_cur, |d| {
                                d.opacity(0.0)
                                    .group_hover("resume-tile", |s| s.opacity(1.0))
                            })
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(
                                div()
                                    .size(px(26.0))
                                    .rounded(px(Radii::PILL))
                                    .bg(palette.accent)
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .child(icon_svg(play_icon, 12.0, palette.accent_contrast)),
                            ),
                    ),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(1.5))
                    .child(
                        div()
                            .text_size(px(12.8 * scale))
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(if is_cur {
                                palette.accent
                            } else {
                                palette.text_primary
                            })
                            .child(ellipsized_track_title(&track.title, 12.8 * scale, palette)),
                    )
                    .child(
                        div()
                            .text_size(px(11.4 * scale))
                            .text_color(palette.text_secondary)
                            .truncate()
                            .id(("recent-artist",idx)).cursor_pointer().hover(|s|s.underline())
                            .on_click(cx.listener(move|this,_,_,cx|{cx.stop_propagation();this.track_artist_sheet(tid);cx.notify();}))
                            .child(crate::i18n::artist(&track.artist).to_owned()),
                    ),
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
                        .child(crate::i18n::tr("Reprendre l'écoute", "Jump back in")),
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
                            this.navigate(ActiveView::MostPlayed);
                            cx.notify();
                        }))
                        .child(crate::i18n::tr("Populaires ›", "Most played ›")),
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

    let compact_title = app.table_width.get() / scale < if is_mobile { 345.0 } else { 560.0 };
    let title = if is_popular {
        crate::i18n::tr("Populaires", "Most played")
    } else if compact_title || layout.is_wide() {
        crate::i18n::tr("Morceaux", "Tracks")
    } else {
        crate::i18n::tr("Tous les morceaux", "All tracks")
    };
    let subtitle = if is_popular {
        if played_count == 0 {
            crate::i18n::tr("Aucune écoute enregistrée pour l'instant", "No plays yet").to_string()
        } else {
            crate::tf!("{total_plays} écoutes · {played_count} titres écoutés", "{total_plays} plays · {played_count} tracks played")
        }
    } else {
        let total_secs: f64 = app.tracks.iter().map(|t| t.duration_secs).sum();
        format!("{} · {} · {}",
            crate::i18n::tracks(app.tracks.len()),
            format_total_minutes(total_secs),
            crate::i18n::albums(app.albums.len())
        )
    };

    let white_circle_bg = rgba_u8(255, 255, 255, 1.0);
    let white_circle_hover = rgba_u8(242, 238, 232, 1.0);
    let white_circle_border = palette.border_strong;
    let star_on_white = rgba_u8(154, 91, 6, 1.0);
    let shuffle_on_white = rgba_u8(28, 25, 23, 1.0);

    let play_all_ids = Rc::clone(&active_ids);
    let play_all_ctx = if is_popular {
        crate::i18n::tr("Depuis « Populaires »", "From Most played")
    } else {
        crate::i18n::tr("Depuis « Tous les morceaux »", "From All tracks")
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
                                .text_size(px((if is_mobile || compact_title {
                                    21.0
                                } else if layout.is_wide() {
                                    32.
                                } else {
                                    25.0
                                }) * scale))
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
                                crate::i18n::tr("Tout lire", "Play all"),
                                palette,
                            )
                            .on_click(cx.listener(
                                move |this, _, _, cx| {
                                    cx.stop_propagation();
                                    this.play_track_with_context(
                                        tid,
                                        Some((*ids_play).clone()),
                                        play_all_ctx,
                                    );
                                    cx.notify();
                                },
                            )),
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
                                crate::i18n::tr("Aléatoire", "Shuffle"),
                                palette,
                            )
                            .on_click(cx.listener(
                                move |this, _, _, cx| {
                                    cx.stop_propagation();
                                    this.start_shuffled_playback((*active_ids).clone());
                                    cx.notify();
                                },
                            )),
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
                .child(crate::i18n::tr("Bienvenue dans Sonydy", "Welcome to Sonydy")),
        )
        .child(
            div()
                .max_w(px(500.0))
                .text_size(px(14.0 * scale))
                .text_color(palette.text_secondary)
                .child(
                    crate::i18n::tr("Ajoutez votre dossier musical ou importez des fichiers audio. Votre collection, vos pochettes et vos formats haute résolution sont prêts instantanément.", "Add a music folder or import audio files to explore your collection, cover art and high-resolution music."),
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
                        crate::i18n::tr("Choisir un dossier", "Choose a folder"),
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
                        crate::i18n::tr("Importer des fichiers", "Import files"),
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
        .collect();

    let match_count = matched_ids.len();
    let album_count = matched_albums.len();
    let filter = app.search_filter;
    let show_tracks = filter == SearchFilter::Tracks || filter == SearchFilter::All;
    let show_albums = (filter == SearchFilter::Albums || filter == SearchFilter::All)
        && !matched_albums.is_empty();
    let is_virtualized = filter == SearchFilter::Tracks && match_count > VIRTUALIZE_THRESHOLD;

    let first_id = matched_ids.first().copied();
    let queue = Rc::new(matched_ids);
    let play_all_queue = Rc::clone(&queue);
    let search_ctx = crate::tf!("Recherche « {} »", "Search for “{}”", app.search_query.trim());

    let tracks_body = if !show_tracks {
        None
    } else if is_virtualized {
        Some(
            render_virtualized_track_list(
                app,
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
            .filter_map(|&id| app.track_by_id(id))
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
        let max_w = if layout.is_wide() { 1240.0 } else { 1020.0 };
        let avail_w = content_width_px.min(max_w).max(280.0);
        let gap = if is_mobile { 12.0 } else { 16.0 };
        let min_card_w = if is_mobile { 148.0 } else { 168.0 };
        let cols = (((avail_w + gap) / (min_card_w + gap)).floor() as usize).clamp(2, 5);
        let card_w = ((avail_w - gap * (cols as f32 - 1.0)) / cols as f32)
            .floor()
            .max(120.0);
        let cur_tid = app.current_track_id;
        let is_playing = app.playback.is_playing;

        let mut grid = div().flex().flex_wrap().gap(px(gap));
        for (idx, alb) in matched_albums.iter().enumerate() {
            let is_cur = cur_tid.is_some_and(|cid| alb.track_ids.contains(&cid));
            grid = grid.child(render_album_card(
                alb, idx, card_w, is_cur, app.disc_hover==Some(idx),app.disc_leaving==Some(idx),is_playing, palette, scale, cx,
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
                .child(crate::i18n::tr("Aucun album correspondant.", "No matching albums.")),
        )
    } else {
        None
    };

    let filter_pill =
        |id: &'static str, label: String, target: SearchFilter, cx: &mut Context<SonydyApp>| {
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
                                .child(format!("{} ({}) · {}",
                                    crate::i18n::tracks(match_count), format_total_minutes(total_secs), crate::i18n::albums(album_count)
                                )),
                        ),
                )
                .when_some(first_id, |d, tid| {
                    d.child(
                        primary_button(
                            "search-play-all",
                            Some("icons/play.svg"),
                            crate::i18n::tr("Tout lire", "Play all"),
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
                    crate::tf!("Morceaux ({match_count})", "Tracks ({match_count})"),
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
                    crate::tf!("Tout ({})", "All ({})", match_count + album_count),
                    SearchFilter::All,
                    cx,
                )),
        )
        .when_some(tracks_body, |d, body| d.child(body))
        .when_some(albums_section, |d, sec| d.child(sec))
}
