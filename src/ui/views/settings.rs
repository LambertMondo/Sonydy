use crate::app::{SettingsTab, SonydyApp};
use crate::audio::SUPPORTED_FORMAT_BADGES;
use crate::models::{AccentPreset, CloseBehavior, FontScale, ListDensity, ThemeId};
use crate::theme::{Radii, ThemePalette};
use crate::ui::components::artwork::artwork_box;
use crate::ui::components::button::{
    glass_button, icon_button, icon_svg, play_circle_button, tinted_button, toggle_switch,
};
use crate::ui::components::glass_panel::{choice_group, format_badge, glass_card, glass_elevated};
use crate::ui::components::modal::keyboard_shortcuts;
use crate::ui::components::slider::interactive_slider;
use crate::ui::layout::LayoutMode;
use gpui::{div, prelude::*, px, Context, IntoElement};

pub fn render_settings_view(
    app: &SonydyApp,
    layout: LayoutMode,
    palette: &ThemePalette,
    cx: &mut Context<SonydyApp>,
) -> impl IntoElement {
    let scale = app.font_scale();
    let width = app.table_width.get();
    let is_mobile = layout == LayoutMode::Mobile || width < 445.;
    let stacked = width / scale < 760.;
    let theme_columns = if width < 470. {
        1
    } else if width < 720. {
        2
    } else {
        3
    };
    let native_accent = ThemePalette::preview_swatch(app.settings.theme).2;
    let s = &app.settings;
    let active_tab = app.settings_tab;
    let card_pad = if is_mobile { 14.0 } else { 18.0 };

    // Section tabs (no `All` filter: opens directly on Appearance)
    let mut tabs_bar = div()
        .max_w_full()
        .p(px(4.0))
        .rounded(px(if width < 386. { 16. } else { Radii::PILL }))
        .bg(palette.surface_subtle)
        .border_1()
        .border_color(palette.border)
        .flex()
        .flex_wrap()
        .items_center()
        .gap(px(4.0));

    for tab in SettingsTab::ALL {
        let selected = active_tab == tab;
        let hover_bg = palette.surface_hover;
        tabs_bar = tabs_bar.child(
            div()
                .id(("settings-tab", tab as usize))
                .h(px(32.0))
                .px(px(if width < 386. { 6.0 } else { 13.0 }))
                .rounded(px(Radii::PILL))
                .bg(if selected {
                    palette.accent_soft
                } else {
                    gpui::transparent_black()
                })
                .when(selected, |d| {
                    d.border_1().border_color(palette.tinted_border)
                })
                .flex()
                .items_center()
                .text_size(px(if width < 386. { 11. } else { 12.6 }))
                .font_weight(if selected {
                    gpui::FontWeight::SEMIBOLD
                } else {
                    gpui::FontWeight::MEDIUM
                })
                .text_color(if selected {
                    palette.accent
                } else {
                    palette.text_secondary
                })
                .cursor_pointer()
                .when(!selected, |d| d.hover(move |st| st.bg(hover_bg)))
                .on_click(cx.listener(move |this, _, _, cx| {
                    cx.stop_propagation();
                    this.settings_tab = tab;
                    cx.notify();
                }))
                .child(tab.label()),
        );
    }

    let section_heading = |title: &'static str, hint: Option<String>| {
        div()
            .px(px(2.0))
            .flex()
            .flex_col()
            .gap(px(2.0))
            .child(
                div()
                    .text_size(px(15.0 * scale))
                    .font_weight(gpui::FontWeight::BOLD)
                    .text_color(palette.text_primary)
                    .child(title),
            )
            .when_some(hint, |d, h| {
                d.child(
                    div()
                        .text_size(px(12.4))
                        .text_color(palette.text_secondary)
                        .child(h),
                )
            })
    };

    let setting_row =
        |first: bool, title: &'static str, hint: &'static str, control: gpui::AnyElement| {
            div()
                .min_h(px(52.0))
                .px(px(card_pad))
                .py(px(11.0))
                .when(!first, |d| d.border_t_1().border_color(palette.border))
                .flex()
                .when(stacked, |d| d.flex_col().items_start().gap(px(10.0)))
                .when(!stacked, |d| {
                    d.flex_row().items_center().justify_between().gap(px(18.0))
                })
                .child(
                    div()
                        .min_w_0()
                        .when(stacked, |d| d.w_full())
                        .when(!stacked, |d| d.flex_1())
                        .flex()
                        .flex_col()
                        .gap(px(2.0))
                        .child(
                            div()
                                .text_size(px(13.8 * scale))
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .text_color(palette.text_primary)
                                .child(title),
                        )
                        .child(
                            div()
                                .text_size(px(12.2))
                                .text_color(palette.text_secondary)
                                .child(hint),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_shrink_0()
                        .max_w_full()
                        .when(stacked, |d| d.w_full())
                        .when(!stacked, |d| d.max_w(gpui::relative(0.56)))
                        .child(control),
                )
        };

    let pill_choice = |id: &'static str, label: &'static str, active: bool| {
        div()
            .id(id)
            .h(px(32.0))
            .px(px(12.0))
            .rounded(px(999.0))
            .bg(if active {
                palette.accent_soft
            } else {
                palette.surface_subtle
            })
            .border_1()
            .border_color(if active {
                palette.accent
            } else {
                palette.border
            })
            .flex()
            .items_center()
            .text_size(px(12.3))
            .font_weight(if active {
                gpui::FontWeight::SEMIBOLD
            } else {
                gpui::FontWeight::NORMAL
            })
            .text_color(if active {
                palette.accent
            } else {
                palette.text_secondary
            })
            .cursor_pointer()
            .child(label)
    };

    let tab_body = match active_tab {
        SettingsTab::Appearance => {
            // Live preview of the floating player (the dock is hidden in Settings)
            let cur_track = app.current_track();
            let preview_title = cur_track
                .as_ref()
                .map(|t| crate::i18n::title(&t.title).to_owned())
                .unwrap_or_else(|| crate::i18n::tr("Votre musique en cours", "Your current track").to_string());
            let preview_artist = cur_track
                .as_ref()
                .map(|t| crate::i18n::artist(&t.artist).to_owned())
                .unwrap_or_else(|| crate::i18n::tr("Artiste", "Artist").to_string());
            let preview_fmt = cur_track
                .as_ref()
                .map(|t| t.format.clone())
                .unwrap_or_else(|| "FLAC".to_string());

            let live_preview = glass_card(palette).rounded(px(Radii::PANEL))
                .p(px(card_pad))
                .flex()
                .when(stacked, |d| d.flex_col().items_start())
                .when(!stacked, |d| d.flex_row().items_center().justify_between())
                .gap(px(14.0))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap(px(3.0))
                        .child(
                            div()
                                .text_size(px(11.0))
                                .font_weight(gpui::FontWeight::BOLD)
                                .text_color(palette.accent)
                                .child(crate::i18n::tr("APERÇU EN DIRECT", "LIVE PREVIEW")),
                        )
                        .child(
                            div()
                                .text_size(px(13.0 * scale))
                                .text_color(palette.text_secondary)
                                .child(crate::i18n::tr("Le thème, la couleur et l’opacité changent dès votre sélection.", "Changes to theme, color and opacity appear immediately.")),
                        ),
                )
                .child(
                    glass_elevated(palette)
                        .relative()
                        .when(stacked, |d| d.w_full()).when(!stacked,|d|d.w(px(300.)))
                        .flex_shrink_0()
                        .px(px(11.0))
                        .py(px(8.0))
                        .rounded(px(Radii::CARD))
                        .bg(gpui::transparent_black())
                        .child(crate::ui::components::frost::glass(app, palette, crate::ui::components::frost::Bar::Player, Radii::CARD - 1.))
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(10.0))
                        .child(
                            div()
                                .relative()
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .items_center()
                                .gap(px(9.0))
                                .child(artwork_box(
                                    cur_track.as_ref().and_then(|t| t.artwork_path.as_ref()),
                                    &preview_title,
                                    34.0,
                                    8.0,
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
                                                .text_size(px(12.6))
                                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                                .text_color(palette.text_primary)
                                                .truncate()
                                                .child(preview_title),
                                        )
                                        .child(
                                            div()
                                                .text_size(px(11.0))
                                                .text_color(palette.text_secondary)
                                                .truncate()
                                                .child(preview_artist),
                                        ),
                                ),
                        )
                        .child(
                            div()
                                .relative()
                                .flex()
                                .items_center()
                                .gap(px(6.0))
                                .flex_shrink_0()
                                .when(s.show_format_badges, |d| {
                                    d.child(format_badge(preview_fmt, palette))
                                })
                                .child(
                                    play_circle_button(
                                        "settings-preview-play",
                                        app.playback.is_playing,
                                        30.0,
                                        palette,
                                    )
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        cx.stop_propagation();
                                        this.toggle_play();
                                        cx.notify();
                                    })),
                                ),
                        ),
                );

            // 1. Native theme cards
            let mut theme_row = div().flex().w_full().flex_wrap().gap(px(12.0));

            for theme_id in ThemeId::ALL {
                let active = s.theme == theme_id;
                let (bg, surface, accent, line) = ThemePalette::preview_swatch(theme_id);
                let border_strong = palette.border_strong;
                theme_row = theme_row.child(
                    div()
                        .id(("theme-opt", theme_id as usize))
                        .min_w_0()
                        .flex_1()
                        .min_w(gpui::relative(match theme_columns {
                            1 => 1.,
                            2 => 0.46,
                            _ => 0.30,
                        }))
                        .p(px(12.0))
                        .rounded(px(14.0))
                        .bg(if active {
                            palette.accent_soft
                        } else {
                            palette.surface_subtle
                        })
                        .border_1()
                        .border_color(if active {
                            palette.accent
                        } else {
                            palette.border
                        })
                        .flex()
                        .flex_col()
                        .gap(px(8.0))
                        .cursor_pointer()
                        .hover(move |st| st.border_color(border_strong))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            cx.stop_propagation();
                            this.set_theme(theme_id);
                            cx.notify();
                        }))
                        .child(
                            div()
                                .h(px(74.0))
                                .p(px(8.0))
                                .rounded(px(10.0))
                                .bg(bg)
                                .border_1()
                                .border_color(palette.border)
                                .flex()
                                .gap(px(6.0))
                                .child(
                                    div()
                                        .w(px(56.0))
                                        .h_full()
                                        .p(px(6.0))
                                        .rounded(px(6.0))
                                        .bg(surface)
                                        .flex()
                                        .flex_col()
                                        .gap(px(5.0))
                                        .child(
                                            div()
                                                .w(px(28.0))
                                                .h(px(5.0))
                                                .rounded(px(99.0))
                                                .bg(accent),
                                        )
                                        .child(div().w_full().h(px(4.5)).rounded(px(99.0)).bg(line))
                                        .child(
                                            div().w(px(32.0)).h(px(4.5)).rounded(px(99.0)).bg(line),
                                        ),
                                )
                                .child(
                                    div()
                                        .flex_1()
                                        .h_full()
                                        .p(px(6.0))
                                        .flex()
                                        .flex_col()
                                        .gap(px(5.0))
                                        .child(
                                            div().w(px(64.0)).h(px(5.0)).rounded(px(99.0)).bg(line),
                                        )
                                        .child(div().w_full().h(px(4.5)).rounded(px(99.0)).bg(line))
                                        .child(
                                            div()
                                                .mt_auto()
                                                .w_full()
                                                .h(px(14.0))
                                                .rounded(px(5.0))
                                                .bg(surface),
                                        ),
                                ),
                        )
                        .child(
                            div()
                                .text_size(px(13.8 * scale))
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .text_color(palette.text_primary)
                                .child(theme_id.display_name()),
                        )
                        .child(
                            div()
                                .text_size(px(12.0))
                                .text_color(palette.text_secondary)
                                .child(theme_id.description()),
                        ),
                );
            }

            // 2. Accent colors
            let mut accent_row = div().w_full().flex().flex_wrap().gap(px(8.0));
            for preset in AccentPreset::ALL {
                let active = s.accent == preset;
                let dot_color = ThemePalette::accent_swatch(preset, palette.is_dark, native_accent);
                accent_row = accent_row.child(
                    div()
                        .id(("accent-opt", preset as usize))
                        .h(px(34.0))
                        .px(px(12.0))
                        .rounded(px(999.0))
                        .bg(if active {
                            palette.accent_soft
                        } else {
                            palette.surface_subtle
                        })
                        .border_1()
                        .border_color(if active {
                            palette.accent
                        } else {
                            palette.border
                        })
                        .flex()
                        .items_center()
                        .gap(px(7.0))
                        .cursor_pointer()
                        .on_click(cx.listener(move |this, _, _, cx| {
                            cx.stop_propagation();
                            this.set_accent(preset);
                            cx.notify();
                        }))
                        .child(div().size(px(12.0)).rounded(px(999.0)).bg(dot_color))
                        .child(
                            div()
                                .text_size(px(12.5))
                                .font_weight(if active {
                                    gpui::FontWeight::SEMIBOLD
                                } else {
                                    gpui::FontWeight::NORMAL
                                })
                                .text_color(if active {
                                    palette.text_primary
                                } else {
                                    palette.text_secondary
                                })
                                .child(preset.label()),
                        ),
                );
            }

            let opacity_ratio = ((s.glass_opacity as f32 - 55.0) / 41.0).clamp(0.0, 1.0);
            let opacity_handle = cx.entity().clone();

            div()
                .flex()
                .flex_col()
                .gap(px(18.0))
                .child(live_preview)
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(9.0))
                        .child(section_heading(crate::i18n::tr("Thèmes & Couleur d'accent", "Themes and accent color"), None))
                        .child(
                            choice_group(palette)
                                .p(px(card_pad))
                                .gap(px(14.0))
                                .child(theme_row)
                                .child(
                                    div()
                                        .pt(px(12.0))
                                        .border_t_1()
                                        .border_color(palette.border)
                                        .flex()
                                        .flex_col()
                                        .gap(px(8.0))
                                        .child(
                                            div()
                                                .text_size(px(13.4 * scale))
                                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                                .text_color(palette.text_primary)
                                                .child(crate::i18n::tr("Couleur d'accent", "Accent color")),
                                        )
                                        .child(accent_row),
                                ),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(9.0))
                        .child(section_heading(crate::i18n::tr("Atmosphère & Lisibilité", "Ambience and readability"), None))
                        .child(
                            choice_group(palette)
                                .child(setting_row(
                                    true,
                                    crate::i18n::tr("Opacité du lecteur flottant", "Floating player opacity"),
                                    crate::i18n::tr("Ajuste la transparence de la barre de lecture et des fenêtres superposées", "Adjust the transparency of the player bar and overlays"),
                                    div()
                                        .when(stacked, |d| d.w_full()).when(!stacked,|d|d.w(px(205.)))
                                        .flex()
                                        .items_center()
                                        .gap(px(10.0))
                                        .child(div().flex_1().child(interactive_slider(
                                            "opt-glass-opacity",
                                            opacity_ratio,
                                            palette,
                                            move |r, _, cx| {
                                                opacity_handle.update(cx, |this, cx| {
                                                    let pct = (55.0 + r * 41.0).round() as u8;
                                                    this.set_glass_opacity(pct);
                                                    cx.notify();
                                                });
                                            },
                                        )))
                                        .child(
                                            div()
                                                .w(px(40.0))
                                                .text_size(px(12.5))
                                                .text_color(palette.text_secondary)
                                                .flex()
                                                .justify_end()
                                                .child(format!("{}%", s.glass_opacity)),
                                        )
                                        .into_any_element(),
                                ))
                                .child(setting_row(
                                    false,
                                    crate::i18n::tr("Atmosphère dynamique de la pochette", "Ambient cover colors"),
                                    crate::i18n::tr("Diffuse en douceur les couleurs du morceau en cours sur la fenêtre et le lecteur", "Blend the colors of the current artwork into the window and player"),
                                    toggle_switch("opt-ambient", s.ambient_glow, palette)
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            cx.stop_propagation();
                                            this.toggle_ambient_glow();
                                            cx.notify();
                                        }))
                                        .into_any_element(),
                                ))
                                .child(setting_row(
                                    false,
                                    crate::i18n::tr("Halo rythmique autour de la pochette", "Rhythmic cover glow"),
                                    crate::i18n::tr("Anime le fond flouté et le halo de la pochette au rythme des basses", "Pulse the blurred background and cover glow with the bass"),
                                    toggle_switch("opt-beat-pulse", s.beat_pulse, palette)
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            cx.stop_propagation();
                                            this.toggle_beat_pulse();
                                            cx.notify();
                                        }))
                                        .into_any_element(),
                                ))
                                .child(setting_row(
                                    false,
                                    crate::i18n::tr("Densité des listes", "List density"),
                                    crate::i18n::tr("Espace vertical autour de chaque piste", "Vertical spacing between tracks"),
                                    div()
                                        .flex().flex_wrap().max_w_full()
                                        .gap(px(6.0))
                                        .child(
                                            pill_choice(
                                                "dens-airy",
                                                ListDensity::Airy.label(),
                                                s.density == ListDensity::Airy,
                                            )
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                cx.stop_propagation();
                                                this.set_density(ListDensity::Airy);
                                                cx.notify();
                                            })),
                                        )
                                        .child(
                                            pill_choice(
                                                "dens-compact",
                                                ListDensity::Compact.label(),
                                                s.density == ListDensity::Compact,
                                            )
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                cx.stop_propagation();
                                                this.set_density(ListDensity::Compact);
                                                cx.notify();
                                            })),
                                        )
                                        .into_any_element(),
                                ))
                                .child(setting_row(
                                    false,
                                    crate::i18n::tr("Taille du texte", "Text size"),
                                    crate::i18n::tr("Adapte l'échelle typographique globale", "Adjust the text size throughout the app"),
                                    div()
                                        .flex().flex_wrap().max_w_full()
                                        .gap(px(6.0))
                                        .child(
                                            pill_choice(
                                                "font-normal",
                                                FontScale::Normal.label(),
                                                s.font_scale == FontScale::Normal,
                                            )
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                cx.stop_propagation();
                                                this.set_font_scale(FontScale::Normal);
                                                cx.notify();
                                            })),
                                        )
                                        .child(
                                            pill_choice(
                                                "font-large",
                                                FontScale::Large.label(),
                                                s.font_scale == FontScale::Large,
                                            )
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                cx.stop_propagation();
                                                this.set_font_scale(FontScale::Large);
                                                cx.notify();
                                            })),
                                        )
                                        .into_any_element(),
                                ))
                                .child(setting_row(
                                    false,
                                    crate::i18n::tr("Nombre de lectures", "Play counts"),
                                    crate::i18n::tr("Afficher le compteur lorsque la largeur le permet", "Show play counts when there is enough space"),
                                    toggle_switch("opt-counts", s.show_play_counts, palette)
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            cx.stop_propagation();
                                            this.toggle_play_counts();
                                            cx.notify();
                                        }))
                                        .into_any_element(),
                                ))
                                .child(setting_row(
                                    false,
                                    crate::i18n::tr("Afficher les badges de format audio", "Show audio format badges"),
                                    crate::i18n::tr("Affiche FLAC, MP3, OPUS, ALAC, WAV… sur les pistes et le lecteur", "Show FLAC, MP3, OPUS, ALAC, WAV and other formats on tracks and in the player"),
                                    toggle_switch("opt-formats", s.show_format_badges, palette)
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            cx.stop_propagation();
                                            this.toggle_format_badges();
                                            cx.notify();
                                        }))
                                        .into_any_element(),
                                )),
                        ),
                )
                .into_any_element()
        }
        SettingsTab::Audio => {
            let mut devices_row = div().w_full().flex().flex_wrap().gap(px(8.0));
            let is_default_dev = s.output_device.is_none();
            devices_row = devices_row.child(
                div()
                    .id("dev-default")
                    .h(px(34.0))
                    .px(px(12.0))
                    .rounded(px(10.0))
                    .bg(if is_default_dev {
                        palette.accent_soft
                    } else {
                        palette.surface_subtle
                    })
                    .border_1()
                    .border_color(if is_default_dev {
                        palette.accent
                    } else {
                        palette.border
                    })
                    .flex()
                    .items_center()
                    .text_size(px(12.5))
                    .text_color(if is_default_dev {
                        palette.accent
                    } else {
                        palette.text_secondary
                    })
                    .cursor_pointer()
                    .on_click(cx.listener(|this, _, _, cx| {
                        cx.stop_propagation();
                        this.select_output_device(None);
                        cx.notify();
                    }))
                    .child(crate::i18n::tr("Sortie système par défaut", "System default")),
            );

            for (idx, dev_name) in app.output_devices.iter().enumerate() {
                let active = s.output_device.as_deref() == Some(dev_name.as_str());
                let chosen = dev_name.clone();
                devices_row = devices_row.child(
                    div()
                        .id(("dev-opt", idx))
                        .max_w_full()
                        .h(px(34.0))
                        .px(px(12.0))
                        .rounded(px(10.0))
                        .bg(if active {
                            palette.accent_soft
                        } else {
                            palette.surface_subtle
                        })
                        .border_1()
                        .border_color(if active {
                            palette.accent
                        } else {
                            palette.border
                        })
                        .flex()
                        .items_center()
                        .text_size(px(12.5))
                        .text_color(if active {
                            palette.accent
                        } else {
                            palette.text_secondary
                        })
                        .cursor_pointer()
                        .on_click(cx.listener(move |this, _, _, cx| {
                            cx.stop_propagation();
                            this.select_output_device(Some(chosen.clone()));
                            cx.notify();
                        }))
                        .child(div().min_w_0().truncate().child(dev_name.clone())),
                );
            }

            let mut format_chips = div().flex().flex_wrap().gap(px(6.0));
            for badge in SUPPORTED_FORMAT_BADGES {
                format_chips = format_chips.child(format_badge(*badge, palette));
            }

            div()
                .flex()
                .flex_col()
                .gap(px(10.0))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(10.0))
                        .when(is_mobile, |d| d.flex_col().items_start())
                        .child(section_heading(
                            crate::i18n::tr("Sortie audio & Lecture", "Audio output and playback"),
                            Some(crate::tf!("Sortie active : {}", "Current output · {}", crate::i18n::output(&app.playback.active_device))),
                        ))
                        .child(
                            tinted_button(
                                "opt-refresh-dev",
                                Some("icons/refresh.svg"),
                                crate::i18n::tr("Actualiser", "Refresh"),
                                palette,
                            )
                            .on_click(cx.listener(|this, _, _, cx| {
                                cx.stop_propagation();
                                this.refresh_output_devices();
                                cx.notify();
                            })),
                        ),
                )
                .child(
                    choice_group(palette)
                        .child(
                            div()
                                .p(px(card_pad))
                                .flex()
                                .flex_col()
                                .gap(px(8.0))
                                .child(
                                    div()
                                        .text_size(px(13.4 * scale))
                                        .font_weight(gpui::FontWeight::SEMIBOLD)
                                        .text_color(palette.text_primary)
                                        .child(crate::i18n::tr("Périphérique de sortie", "Output device")),
                                )
                                .child(devices_row),
                        )
                        .child(setting_row(
                            false,
                            crate::i18n::tr("Rééchantillonnage haute fidélité", "High-quality resampling"),
                            crate::i18n::tr("Préserve la clarté des fichiers 44.1 / 48 / 96 / 192 kHz", "Preserve detail at 44.1, 48, 96 and 192 kHz"),
                            toggle_switch("opt-resample", s.high_precision_resampling, palette)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    cx.stop_propagation();
                                    this.toggle_resampling();
                                    cx.notify();
                                }))
                                .into_any_element(),
                        ))
                        .child(
                            div()
                                .px(px(card_pad))
                                .py(px(12.0))
                                .border_t_1()
                                .border_color(palette.border)
                                .flex()
                                .flex_col()
                                .gap(px(8.0))
                                .child(
                                    div()
                                        .text_size(px(12.2))
                                        .text_color(palette.text_secondary)
                                        .child(crate::i18n::tr("Formats audio lus nativement :", "Supported audio formats")),
                                )
                                .child(format_chips),
                        ),
                )
                .into_any_element()
        }
        SettingsTab::Library => {
            let mut folders_list = div().flex().flex_col().gap(px(6.0));
            if s.library_folders.is_empty() {
                folders_list = folders_list.child(
                    div()
                        .py(px(8.0))
                        .text_size(px(13.0))
                        .text_color(palette.text_muted)
                        .child(
                            crate::i18n::tr("Aucun dossier ajouté. Cliquez sur « Ajouter un dossier » ci-dessous.", "No folders yet. Select “Add folder” below."),
                        ),
                );
            } else {
                for (idx, folder) in s.library_folders.iter().enumerate() {
                    folders_list = folders_list.child(
                        div()
                            .px(px(12.0))
                            .py(px(8.0))
                            .rounded(px(10.0))
                            .bg(palette.surface_subtle)
                            .border_1()
                            .border_color(palette.border)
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
                                    .child(icon_svg("icons/folder.svg", 15.0, palette.accent))
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .truncate()
                                            .text_size(px(12.8))
                                            .text_color(palette.text_primary)
                                            .child(folder.display().to_string()),
                                    ),
                            )
                            .child(
                                icon_button(
                                    ("rm-folder", idx),
                                    "icons/trash.svg",
                                    14.5,
                                    28.0,
                                    palette.text_muted,
                                    palette,
                                )
                                .on_click(cx.listener(
                                    move |this, _, _, cx| {
                                        cx.stop_propagation();
                                        this.remove_library_folder(idx);
                                        cx.notify();
                                    },
                                )),
                            ),
                    );
                }
            }

            div()
                .flex()
                .flex_col()
                .gap(px(10.0))
                .child(section_heading(
                    crate::i18n::tr("Bibliothèque locale", "Local library"),
                    Some(crate::i18n::tr("Vos dossiers musicaux indexés et suivis automatiquement.", "Your music folders are indexed and monitored automatically.").to_string()),
                ))
                .child(
                    choice_group(palette)
                        .child(
                            div()
                                .p(px(card_pad))
                                .flex()
                                .flex_col()
                                .gap(px(12.0))
                                .child(folders_list)
                                .child(
                                    div()
                                        .flex()
                                        .flex_wrap()
                                        .gap(px(8.0))
                                        .child(
                                            tinted_button(
                                                "opt-add-folder",
                                                Some("icons/folder.svg"),
                                                crate::i18n::tr("Ajouter un dossier", "Add folder"),
                                                palette,
                                            )
                                            .on_click(
                                                cx.listener(|this, _, _, cx| {
                                                    cx.stop_propagation();
                                                    this.pick_and_add_folder();
                                                    cx.notify();
                                                }),
                                            ),
                                        )
                                        .child(
                                            glass_button(
                                                "opt-add-files",
                                                Some("icons/plus.svg"),
                                                crate::i18n::tr("Importer des fichiers", "Import files"),
                                                palette,
                                            )
                                            .on_click(
                                                cx.listener(|this, _, _, cx| {
                                                    cx.stop_propagation();
                                                    this.pick_and_add_files();
                                                    cx.notify();
                                                }),
                                            ),
                                        )
                                        .child(
                                            glass_button(
                                                "opt-rescan",
                                                Some("icons/refresh.svg"),
                                                if app.is_scanning {
                                                    crate::i18n::tr("Analyse en cours…", "Scanning…")
                                                } else {
                                                    crate::i18n::tr("Rescanner", "Rescan")
                                                },
                                                palette,
                                            )
                                            .on_click(
                                                cx.listener(|this, _, _, cx| {
                                                    cx.stop_propagation();
                                                    this.trigger_rescan(true);
                                                    cx.notify();
                                                }),
                                            ),
                                        ),
                                ),
                        )
                        .child(setting_row(
                            false,
                            crate::i18n::tr("Surveillance automatique", "Watch folders"),
                            crate::i18n::tr("Détecte instantanément l'ajout ou la suppression de fichiers musicaux", "Detect when music files are added or removed"),
                            toggle_switch("opt-watch", s.watch_folders, palette)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    cx.stop_propagation();
                                    this.toggle_watch_folders();
                                    cx.notify();
                                }))
                                .into_any_element(),
                        )),
                )
                .into_any_element()
        }
        SettingsTab::Application => {
            let mut shortcuts_grid = div().p(px(card_pad)).flex().flex_col().gap(px(8.0));
            if width < 610. {
                for (keys, desc) in &keyboard_shortcuts() {
                    shortcuts_grid =
                        shortcuts_grid.child(render_shortcut_item(keys, desc, palette));
                }
            } else {
                for pair in keyboard_shortcuts().chunks(2) {
                    let mut row = div().w_full().flex().gap(px(10.0));
                    for (keys, desc) in pair {
                        row = row.child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .child(render_shortcut_item(keys, desc, palette)),
                        );
                    }
                    shortcuts_grid = shortcuts_grid.child(row);
                }
            }

            div()
                .flex()
                .flex_col()
                .gap(px(18.0))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(9.0))
                        .child(section_heading(crate::i18n::tr("Langue", "Language"), None))
                        .child(choice_group(palette).child(setting_row(
                            true,
                            crate::i18n::tr("Langue de Sonydy", "App language"),
                            crate::i18n::tr("Le changement est immédiat", "Changes take effect immediately"),
                            {
                                use crate::i18n::Language;
                                let mut row = div().flex().flex_wrap().gap(px(6.));
                                for (id, label, lang) in [("language-fr", "Français", Language::Fr), ("language-en", "English", Language::En)] {
                                    row = row.child(pill_choice(id, label, s.language == lang).on_click(
                                        cx.listener(move |this, _, _, cx| {
                                            cx.stop_propagation();
                                            this.change_language(lang);
                                            cx.notify();
                                        })
                                    ));
                                }
                                row.into_any_element()
                            }
                        )))
                        .child(section_heading(crate::i18n::tr("Application & Comportement", "App behavior"), None))
                        .child(choice_group(palette).child(setting_row(
                            true,
                            crate::i18n::tr("À la fermeture de la fenêtre", "When closing the window"),
                            crate::i18n::tr("Maintient la lecture active dans la barre système ou quitte complètement", "Keep playing in the system tray or quit Sonydy"),
                            {
                                let mut row = div().max_w_full().flex().flex_wrap().gap(px(6.0));
                                for behavior in CloseBehavior::ALL {
                                    let id = match behavior {
                                        CloseBehavior::Ask => "close-ask",
                                        CloseBehavior::KeepInBackground => "close-bg",
                                        CloseBehavior::Quit => "close-quit",
                                    };
                                    row = row.child(
                                        pill_choice(
                                            id,
                                            behavior.label(),
                                            s.close_behavior == behavior,
                                        )
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            cx.stop_propagation();
                                            this.set_close_behavior(behavior);
                                            cx.notify();
                                        })),
                                    );
                                }
                                row.into_any_element()
                            },
                        ))),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(9.0))
                        .child(section_heading(
                            crate::i18n::tr("Raccourcis clavier", "Keyboard shortcuts"),
                            Some(crate::i18n::tr("Accessibles à tout moment via la touche ? ou l'icône d'aide.", "Press ? or click the help icon at any time.").to_string()),
                        ))
                        .child(choice_group(palette).child(shortcuts_grid)),
                )
                .into_any_element()
        }
        SettingsTab::About => crate::ui::views::about::about_tab(is_mobile, palette),
    };

    div()
        .flex()
        .flex_col()
        .gap(px(18.0))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(4.0))
                .child(
                    div()
                        .text_size(px((if is_mobile { 22.0 } else { 30.0 }) * scale))
                        .font_weight(gpui::FontWeight::EXTRA_BOLD)
                        .text_color(palette.text_primary)
                        .child(crate::i18n::tr("Paramètres", "Settings")),
                )
                .child(
                    div()
                        .text_size(px(13.0 * scale))
                        .text_color(palette.text_secondary)
                        .child(crate::i18n::tr("Apparence, lecture et bibliothèque", "Appearance, playback and library")),
                ),
        )
        .child(div().flex().child(tabs_bar))
        .child(tab_body)
        .rounded(px(Radii::CONTROL))
}

fn render_shortcut_item(
    keys: &'static str,
    desc: &'static str,
    palette: &ThemePalette,
) -> gpui::Div {
    div()
        .px(px(12.0))
        .py(px(8.0))
        .rounded(px(Radii::CONTROL))
        .bg(palette.surface_subtle)
        .border_1()
        .border_color(palette.border)
        .flex()
        .items_center()
        .justify_between()
        .gap(px(10.0))
        .child(
            div()
                .text_size(px(12.8))
                .text_color(palette.text_primary)
                .child(desc),
        )
        .child(
            div()
                .px(px(8.0))
                .py(px(3.0))
                .rounded(px(6.0))
                .bg(palette.surface)
                .border_1()
                .border_color(palette.border_strong)
                .text_size(px(11.4))
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .text_color(palette.accent)
                .child(keys),
        )
}
