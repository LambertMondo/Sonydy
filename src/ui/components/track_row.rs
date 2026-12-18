use crate::app::SonydyApp;
use crate::models::{AllTracksSort, ListDensity, Track};
use crate::theme::{Radii, ThemePalette};
use crate::ui::components::artwork::artwork_box;
use crate::ui::components::button::{eq_bars, icon_button, icon_svg};
use crate::ui::components::glass_panel::{format_badge, glass_card};
use crate::ui::layout::LayoutMode;
use gpui::{
    canvas, div, ease_out_quint, prelude::*, px, uniform_list, Animation, AnimationExt, Context,
    ElementId, IntoElement, Render, SharedString, Window,
};
use std::rc::Rc;
use std::time::Duration;

#[derive(Clone)]
pub struct TrackRowOptions {
    pub show_rank: bool,
    pub playlist_id: Option<i64>,
    pub context_queue: Rc<Vec<i64>>,
}

struct TrackTitleTooltip(SharedString, ThemePalette);

impl Render for TrackTitleTooltip {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .max_w(px(360.0))
            .px(px(10.0))
            .py(px(6.0))
            .rounded(px(Radii::CONTROL))
            .border_1()
            .border_color(self.1.border)
            .bg(gpui::Hsla {
                a: 1.0,
                ..self.1.surface_elevated
            })
            .text_size(px(12.0))
            .text_color(self.1.text_primary)
            .child(self.0.clone())
    }
}

/// One line of text that ends with an ellipsis when it overflows, with the full text in a tooltip.
/// Use it instead of `truncate()`, which GPUI may lay out before the final width is known.
pub fn ellipsized_line(text: &str, font_size: f32, palette: &ThemePalette) -> impl IntoElement {
    title_line(text, font_size, palette, false)
}

pub fn title_line(
    title: &str,
    font_size: f32,
    palette: &ThemePalette,
    centered: bool,
) -> impl IntoElement {
    let title: SharedString = title.replace(['\n', '\r'], " ").into();
    let full_title = title.clone();
    let palette = *palette;
    let font_size = px(font_size);
    let line_height = font_size * 1.4;
    div()
        .id("track-title")
        .w_full()
        .h(line_height)
        .overflow_hidden()
        .tooltip(move |_, cx| {
            cx.new(|_| TrackTitleTooltip(full_title.clone(), palette))
                .into()
        })
        .child(
            canvas(
                // Font from the base style: GPUI's hover style replaces the whole
                // text style, so at paint time a link would lose its weight.
                |_, window, _| window.text_style(),
                // Shape at paint time, with the final cell width and the hover color
                // and underline of a link.
                move |bounds, base, window, cx| {
                    let live = window.text_style();
                    let mut run = base.to_run(title.len());
                    run.color = live.color;
                    run.underline = live.underline.or(run.underline);
                    let mut runs = vec![run];
                    let text = cx
                        .text_system()
                        .line_wrapper(base.font(), font_size)
                        .truncate_line(title, bounds.size.width, "…", &mut runs);
                    let line = window
                        .text_system()
                        .shape_line(text, font_size, &runs, None);
                    let mut origin = bounds.origin;
                    if centered {
                        origin.x += ((bounds.size.width - line.width) / 2.0).max(px(0.));
                    }
                    let _ = line.paint(origin, line_height, window, cx);
                },
            )
            .size_full(),
        )
}

struct Columns {
    stacked: bool,
    counts: bool,
    formats: bool,
}

impl Columns {
    fn for_width(width: f32, mobile: bool, counts: bool) -> Self {
        Self {
            stacked: mobile || width < 670.,
            counts: !mobile && counts && width >= 540.,
            formats: !mobile && width >= 800.,
        }
    }
}

#[test]
fn title_has_priority_on_narrow_screens() {
    let mobile = Columns::for_width(550., true, true);
    assert!(mobile.stacked && !mobile.counts && !mobile.formats);
    let compact = Columns::for_width(530., false, true);
    assert!(compact.stacked && !compact.counts);
    let wide = Columns::for_width(880., false, false);
    assert!(!wide.stacked && !wide.counts && wide.formats);
    assert!(Columns::for_width(680., false, true).counts);
}

/// Shared column geometry (`[# | Thumbnail+Name | Artist | Plays | Duration]`)
/// so the header and every row align to the pixel.
fn table_col_widths(layout: LayoutMode) -> (f32, f32, f32, f32, f32, f32) {
    // (row_px, col_gap, num_w, artist_w, plays_w, dur_w)
    match layout {
        LayoutMode::Wide => (10.0, 12.0, 28.0, 172.0, 72.0, 54.0),
        LayoutMode::Desktop => (10.0, 12.0, 28.0, 166.0, 72.0, 54.0),
        LayoutMode::Tablet => (10.0, 10.0, 26.0, 122.0, 72.0, 52.0),
        LayoutMode::Mobile => (6.0, 6.0, 20.0, 0.0, 24.0, 42.0),
    }
}

/// Track table header:
/// `[ # | Name (sortable) | Artist | Plays (sortable) | Duration (sortable) ]`.
pub fn render_track_table_header(
    app: &SonydyApp,
    sortable: bool,
    current_sort: AllTracksSort,
    layout: LayoutMode,
    palette: &ThemePalette,
    cx: &mut Context<SonydyApp>,
) -> impl IntoElement {
    let is_mobile = layout == LayoutMode::Mobile;
    let columns = Columns::for_width(
        app.table_width.get() / app.font_scale(),
        is_mobile,
        app.settings.show_play_counts,
    );
    let stacked = columns.stacked;
    let show_counts = columns.counts;
    let (row_px, col_gap, num_w, artist_w, plays_w, dur_w) = table_col_widths(layout);
    let hover_bg = palette.surface_hover;

    let name_active = sortable && current_sort.is_alpha();
    let plays_active = sortable && current_sort.is_plays();
    let dur_active = sortable && current_sort.is_duration();

    let name_label = if sortable {
        current_sort.name_col_label()
    } else {
        crate::i18n::tr("Nom", "Name")
    };
    let plays_label = if sortable {
        current_sort.plays_col_label()
    } else {
        crate::i18n::tr("Lecture", "Plays")
    };
    let dur_label = if sortable {
        current_sort.duration_col_label()
    } else {
        crate::i18n::tr("Durée", "Duration")
    };

    let next_alpha = current_sort.next_alpha();
    let next_plays = current_sort.next_plays();
    let next_dur = current_sort.next_duration();

    div()
        .w_full()
        .px(px(row_px))
        .py(px(7.0))
        .border_b_1()
        .border_color(palette.border)
        .flex()
        .items_center()
        .gap(px(col_gap))
        // Col 1: #
        .child(
            div()
                .w(px(num_w))
                .flex_shrink_0()
                .flex()
                .justify_center()
                .text_size(px(11.2))
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .text_color(palette.text_muted)
                .child("#"),
        )
        // Col 2: name (sortable asc / desc)
        .child(
            div()
                .id("tbl-col-name")
                .flex_1()
                .min_w_0()
                .h(px(26.0))
                .px(px(4.0))
                .rounded(px(6.0))
                .flex()
                .items_center()
                .text_size(px(11.5))
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .text_color(if name_active {
                    palette.accent
                } else {
                    palette.text_muted
                })
                .when(sortable, |d| {
                    d.cursor_pointer()
                        .hover(move |s| s.bg(hover_bg))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            cx.stop_propagation();
                            this.set_all_tracks_sort(next_alpha);
                            cx.notify();
                        }))
                })
                .child(name_label),
        )
        // Col 3: artist (desktop / tablet)
        .when(!stacked, |d| {
            d.child(
                div()
                    .w(px(artist_w))
                    .flex_shrink_0()
                    .text_size(px(11.5))
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .text_color(palette.text_muted)
                    .child(crate::i18n::tr("Artiste", "Artist")),
            )
        })
        // Col 4: plays (count + ♥ + +, sortable asc / desc)
        .when(show_counts, |d| {
            d.child(
                div()
                    .id("tbl-col-plays")
                    .w(px(plays_w))
                    .flex_shrink_0()
                    .h(px(26.0))
                    .px(px(4.0))
                    .rounded(px(6.0))
                    .flex()
                    .items_center()
                    .justify_end()
                    .text_size(px(11.5))
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .text_color(if plays_active {
                        palette.accent
                    } else {
                        palette.text_muted
                    })
                    .when(sortable, |d| {
                        d.cursor_pointer()
                            .hover(move |s| s.bg(hover_bg))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                cx.stop_propagation();
                                this.set_all_tracks_sort(next_plays);
                                cx.notify();
                            }))
                    })
                    .child(plays_label),
            )
        })
        // Action space aligned with the rows.
        .child(
            div()
                .w(px(if is_mobile { 54.0 } else { 60.0 }))
                .flex_shrink_0(),
        )
        // Col 6: duration (sortable asc / desc)
        .child(
            div()
                .id("tbl-col-dur")
                .w(px(dur_w))
                .flex_shrink_0()
                .h(px(26.0))
                .px(px(4.0))
                .rounded(px(6.0))
                .flex()
                .items_center()
                .justify_end()
                .text_size(px(11.5))
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .text_color(if dur_active {
                    palette.accent
                } else {
                    palette.text_muted
                })
                .when(sortable, |d| {
                    d.cursor_pointer()
                        .hover(move |s| s.bg(hover_bg))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            cx.stop_propagation();
                            this.set_all_tracks_sort(next_dur);
                            cx.notify();
                        }))
                })
                .child(dur_label),
        )
}

/// Renders one table row `[ # | Thumbnail+Name | Artist | Plays (count + ♥ + +) | Duration ]`.
pub fn render_single_track_row(
    app: &SonydyApp,
    track: &Track,
    idx: usize,
    opts: &TrackRowOptions,
    layout: LayoutMode,
    palette: &ThemePalette,
    cx: &mut Context<SonydyApp>,
) -> impl IntoElement {
    let is_mobile = layout == LayoutMode::Mobile;
    let columns = Columns::for_width(
        app.table_width.get() / app.font_scale(),
        is_mobile,
        app.settings.show_play_counts,
    );
    let stacked = columns.stacked;
    let show_counts = columns.counts;
    let (row_px, col_gap, num_w, artist_w, plays_w, dur_w) = table_col_widths(layout);
    let row_py = match app.settings.density {
        ListDensity::Airy => {
            if is_mobile {
                7.0
            } else {
                8.5
            }
        }
        ListDensity::Compact => 5.5,
    };
    let show_formats = app.settings.show_format_badges && columns.formats;
    let scale = app.font_scale();

    let track_id = track.id;
    let artist_accent = palette.accent;
    let is_current = app.current_track_id == Some(track_id);
    let is_playing_this = is_current && app.playback.is_playing;
    let queue_for_play = Rc::clone(&opts.context_queue);
    let hover_bg = if is_current {
        palette
            .accent
            .opacity(if palette.is_dark { 0.24 } else { 0.18 })
    } else {
        palette.surface_hover
    };

    // # column: animated equalizer (if active) or number at rest; ▶ / ⏸ on row hover
    let idle_rank = if is_current {
        eq_bars(
            ("trk-eq", track_id as usize),
            is_playing_this,
            palette.accent,
        )
    } else {
        let label = if opts.show_rank {
            format!("#{}", idx + 1)
        } else {
            format!("{}", idx + 1)
        };
        div()
            .text_size(px(11.8 * scale))
            .font_weight(if opts.show_rank {
                gpui::FontWeight::SEMIBOLD
            } else {
                gpui::FontWeight::NORMAL
            })
            .text_color(palette.text_muted)
            .child(label)
            .into_any_element()
    };
    let hover_rank_icon = if is_playing_this {
        "icons/pause.svg"
    } else {
        "icons/play.svg"
    };
    let rank_el = div()
        .relative()
        .w(px(num_w))
        .h(px(22.0))
        .flex_shrink_0()
        .flex()
        .items_center()
        .justify_center()
        .child(
            div()
                .flex()
                .items_center()
                .justify_center()
                .group_hover("track-row", |s| s.opacity(0.0))
                .child(idle_rank),
        )
        .child(
            div()
                .absolute()
                .inset_0()
                .flex()
                .items_center()
                .justify_center()
                .opacity(0.0)
                .group_hover("track-row", |s| s.opacity(1.0))
                .child(icon_svg(
                    hover_rank_icon,
                    13.5,
                    if is_current {
                        palette.accent
                    } else {
                        palette.text_primary
                    },
                )),
        );

    let fav_icon = if track.is_favorite {
        "icons/heart-filled.svg"
    } else {
        "icons/heart.svg"
    };
    let fav_color = if track.is_favorite {
        palette.accent
    } else {
        palette.text_muted
    };
    let btn_sz = if is_mobile { 26.0 } else { 28.0 };

    let play_count_text = if track.play_count > 0 {
        format!("{}", track.play_count)
    } else {
        "—".to_string()
    };

    let fav_btn = icon_button(
        ("track-fav", track_id as usize + idx * 100_043),
        fav_icon,
        if is_mobile { 14.0 } else { 15.0 },
        btn_sz,
        fav_color,
        palette,
    )
    .on_click(cx.listener(move |this, _, _, cx| {
        cx.stop_propagation();
        this.toggle_favorite(track_id);
        cx.notify();
    }));

    let plays_cell = div()
        .w(px(plays_w))
        .flex_shrink_0()
        .flex()
        .items_center()
        .justify_end()
        .gap(px(3.5))
        .pr(px(if is_mobile { 0.0 } else { 4.0 }))
        .text_size(px(if is_mobile { 11.2 } else { 11.8 }))
        .text_color(if track.play_count > 0 {
            palette.text_secondary
        } else {
            palette.text_muted
        })
        .when(!is_mobile && track.play_count > 0, |d| {
            d.child(icon_svg("icons/headphones.svg", 11.5, palette.text_muted))
        })
        .child(play_count_text);

    let mut actions = div()
        .flex_shrink_0()
        .flex()
        .items_center()
        .gap(px(if is_mobile { 2.0 } else { 4.0 }))
        .child(fav_btn);

    if let Some(pl_id) = opts.playlist_id {
        actions = actions.child(
            icon_button(
                ("track-rem-pl", track_id as usize + idx * 100_049),
                "icons/trash.svg",
                13.5,
                btn_sz,
                palette.text_muted,
                palette,
            )
            .when(!stacked, |d| {
                d.opacity(0.42).group_hover("track-row", |s| s.opacity(1.0))
            })
            .on_click(cx.listener(move |this, _, _, cx| {
                cx.stop_propagation();
                this.remove_track_from_playlist(pl_id, track_id);
                cx.notify();
            })),
        );
    } else {
        actions = actions.child(
            icon_button(
                ("track-add-pl", track_id as usize + idx * 100_057),
                "icons/plus.svg",
                if is_mobile { 14.0 } else { 15.0 },
                btn_sz,
                palette.text_muted,
                palette,
            )
            .focusable()
            .tab_stop(true)
            .when(!stacked, |d| {
                d.opacity(0.0)
                    .group_hover("track-row", |s| s.opacity(1.0))
                    .focus(|s| s.opacity(1.0))
            })
            .on_key_down(cx.listener(move |this, event: &gpui::KeyDownEvent, _, cx| {
                if matches!(event.keystroke.key.as_str(), "enter" | "space") {
                    cx.stop_propagation();
                    this.open_add_to_playlist_modal(track_id);
                    cx.notify();
                }
            }))
            .on_click(cx.listener(move |this, _, _, cx| {
                cx.stop_propagation();
                this.open_add_to_playlist_modal(track_id);
                cx.notify();
            })),
        );
    }

    div()
        .id(("track-row", track_id as usize + idx * 100_003))
        .group("track-row")
        .on_mouse_down(
            gpui::MouseButton::Right,
            cx.listener(move |this, _, _, cx| {
                cx.stop_propagation();
                this.edit_track(track_id);
                cx.notify();
            }),
        )
        .w_full()
        .px(px(row_px))
        .py(px(row_py))
        .rounded(px(Radii::CONTROL))
        .flex()
        .items_center()
        .gap(px(col_gap))
        .when(is_current, |d| d.bg(palette.accent_soft))
        .hover(move |s| s.bg(hover_bg))
        // Clickable play columns (# + thumbnail + name + artist)
        .child(
            div()
                .id(("track-play", track_id as usize + idx * 100_007))
                .flex_1()
                .min_w_0()
                .flex()
                .items_center()
                .gap(px(col_gap))
                .cursor_pointer()
                .on_click(cx.listener(move |this, _, _, cx| {
                    cx.stop_propagation();
                    if this.current_track_id == Some(track_id)
                        && this.playback.track_id == Some(track_id)
                    {
                        this.toggle_play();
                    } else {
                        this.play_track(track_id, Some((*queue_for_play).clone()));
                    }
                    cx.notify();
                }))
                // Col 1: number / active equalizer / Play on hover
                .child(rank_el)
                // Col 2: thumbnail + name (+ stacked artist on mobile only)
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .items_center()
                        .overflow_hidden()
                        .gap(px(if is_mobile { 8.0 } else { 11.0 }))
                        .child(
                            div()
                                .relative()
                                .id(("track-art", track_id as usize))
                                .group("track-art")
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    cx.stop_propagation();
                                    this.edit_track(track_id);
                                    cx.notify();
                                }))
                                .child(artwork_box(
                                    track.artwork_path.as_ref(),
                                    &track.album,
                                    if is_mobile { 36.0 } else { 40.0 },
                                    Radii::CONTROL,
                                    palette,
                                ))
                                .child(
                                    div()
                                        .absolute()
                                        .inset_0()
                                        .rounded(px(Radii::CONTROL))
                                        .bg(gpui::rgba(0x00000099))
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .opacity(0.)
                                        .group_hover("track-art", |s| s.opacity(1.))
                                        .child(icon_svg("icons/edit.svg", 16., gpui::white())),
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
                                        .w_full()
                                        .flex()
                                        .items_center()
                                        .gap(px(6.0))
                                        .child(
                                            div()
                                                .flex_1()
                                                .min_w_0()
                                                .text_size(px(13.5 * scale))
                                                .font_weight(if is_current {
                                                    gpui::FontWeight::SEMIBOLD
                                                } else {
                                                    gpui::FontWeight::MEDIUM
                                                })
                                                .text_color(if is_current {
                                                    palette.accent
                                                } else {
                                                    palette.text_primary
                                                })
                                                .child(ellipsized_line(
                                                    &track.title,
                                                    13.5 * scale,
                                                    palette,
                                                )),
                                        )
                                        .when(show_formats, |d| {
                                            d.child(format_badge(track.format.clone(), palette))
                                        }),
                                )
                                .when(stacked, |d| {
                                    d.child(
                                        div()
                                            .text_size(px(11.6 * scale))
                                            .text_color(palette.text_secondary)
                                            .id(("artist-link", track_id as usize))
                                            .hover(move |s| s.text_color(artist_accent))
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                cx.stop_propagation();
                                                this.track_artist_sheet(track_id);
                                                cx.notify();
                                            }))
                                            .child(ellipsized_line(
                                                crate::i18n::artist(&track.artist),
                                                11.6 * scale,
                                                palette,
                                            )),
                                    )
                                }),
                        ),
                )
                // Col 3: artist column (desktop / tablet)
                .when(!stacked, |d| {
                    d.child(
                        div()
                            .w(px(artist_w))
                            .flex_shrink_0()
                            .text_size(px(12.6 * scale))
                            .text_color(palette.text_secondary)
                            .id(("artist-link", track_id as usize))
                            .hover(move |s| s.text_color(artist_accent))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                cx.stop_propagation();
                                this.track_artist_sheet(track_id);
                                cx.notify();
                            }))
                            .child(ellipsized_line(
                                crate::i18n::artist(&track.artist),
                                12.6 * scale,
                                palette,
                            )),
                    )
                }),
        )
        .when(show_counts, |d| d.child(plays_cell))
        .child(actions)
        // Duration
        .child(
            div()
                .w(px(dur_w))
                .flex_shrink_0()
                .text_size(px(12.0))
                .text_color(palette.text_muted)
                .flex()
                .justify_end()
                .child(track.duration_formatted()),
        )
}

/// Short track table (favorites, album or playlist details, short search)
/// with an aligned header and a 1 px divider between tracks.
pub fn render_track_list(
    app: &SonydyApp,
    tracks: &[&Track],
    opts: TrackRowOptions,
    layout: LayoutMode,
    palette: &ThemePalette,
    cx: &mut Context<SonydyApp>,
) -> impl IntoElement {
    if tracks.is_empty() {
        return render_empty_track_card(palette).into_any_element();
    }

    let sep_color = palette.border.opacity(0.65);
    let mut list = glass_card(palette)
        .px(px(6.0))
        .pb(px(6.0))
        .pt(px(2.0))
        .flex()
        .flex_col()
        .child(render_track_table_header(
            app,
            false,
            app.settings.all_tracks_sort,
            layout,
            palette,
            cx,
        ));

    for (idx, track) in tracks.iter().enumerate() {
        if idx > 0 {
            list = list.child(
                div()
                    .w_full()
                    .px(px(10.0))
                    .py(px(1.0))
                    .child(div().w_full().h(px(1.0)).bg(sep_color)),
            );
        }
        list = list.child(render_single_track_row(
            app, track, idx, &opts, layout, palette, cx,
        ));
    }

    list.into_any_element()
}

/// Virtualized table (`uniform_list`) with a fixed column header at the top of the card.
pub fn render_virtualized_track_list(
    app: &SonydyApp,
    id: impl Into<ElementId>,
    track_ids: Rc<Vec<i64>>,
    opts: TrackRowOptions,
    layout: LayoutMode,
    palette: &ThemePalette,
    cx: &mut Context<SonydyApp>,
) -> impl IntoElement {
    if track_ids.is_empty() {
        return render_empty_track_card(palette).into_any_element();
    }

    let is_mobile = layout == LayoutMode::Mobile;
    let trailing_spacers: usize = if is_mobile { 4 } else { 2 };
    let real_len = track_ids.len();
    let count = real_len + trailing_spacers;
    let palette_copy = palette.clone();
    let sep_color = palette.border.opacity(0.65);

    let mut container = div()
        .relative()
        .flex_1()
        .min_h_0()
        .w_full()
        .bg(palette.surface)
        .border_t_1()
        .border_l_1()
        .border_r_1()
        .border_color(palette.border)
        .rounded_t(px(Radii::CARD))
        .px(px(6.0))
        .pt(px(2.0))
        .pb_0()
        .flex()
        .flex_col();

    if !palette.no_shadows {
        container = container.shadow(vec![gpui::BoxShadow {
            color: palette.shadow_color,
            offset: gpui::point(px(0.0), px(2.0)),
            blur_radius: px(10.0),
            spread_radius: px(0.0),
        }]);
    }

    container
        .child(render_track_table_header(
            app,
            false,
            AllTracksSort::AlphaAsc,
            layout,
            palette,
            cx,
        ))
        .child(
            uniform_list(
                id,
                count,
                cx.processor(move |this, range: std::ops::Range<usize>, _window, cx| {
                    let mut out = Vec::with_capacity(range.len());
                    for idx in range {
                        if let Some(&tid) = track_ids.get(idx)
                            && let Some(track) = this.track_by_id(tid)
                        {
                            let show_sep = idx + 1 < real_len;
                            out.push(
                                div()
                                    .w_full()
                                    .flex()
                                    .flex_col()
                                    .child(render_single_track_row(
                                        this,
                                        track,
                                        idx,
                                        &opts,
                                        layout,
                                        &palette_copy,
                                        cx,
                                    ))
                                    // Uniform 1 px divider between tracks
                                    .child(
                                        div().w_full().px(px(10.0)).py(px(1.0)).child(
                                            div()
                                                .w_full()
                                                .h(px(1.0))
                                                .when(show_sep, |d| d.bg(sep_color)),
                                        ),
                                    )
                                    .with_animation(
                                        ("vtrack-reveal", tid as usize),
                                        Animation::new(Duration::from_millis(160))
                                            .with_easing(ease_out_quint()),
                                        |el, t| el.opacity(t),
                                    )
                                    .into_any_element(),
                            );
                        } else {
                            out.push(div().w_full().h(px(1.0)).into_any_element());
                        }
                    }
                    out
                }),
            )
            .flex_1()
            .min_h_0()
            .w_full(),
        )
        .into_any_element()
}

fn render_empty_track_card(palette: &ThemePalette) -> impl IntoElement {
    glass_card(palette)
        .p(px(36.0))
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(px(10.0))
        .child(icon_svg("icons/music-note.svg", 32.0, palette.text_muted))
        .child(
            div()
                .text_size(px(14.5))
                .font_weight(gpui::FontWeight::MEDIUM)
                .text_color(palette.text_secondary)
                .child(crate::i18n::tr("Aucun morceau dans cette vue", "No tracks in this view")),
        )
}
