use crate::app::SonydyApp;
use crate::audio::SUPPORTED_FORMAT_BADGES;
use crate::models::{AccentPreset, FontScale, ListDensity, ThemeId};
use crate::theme::ThemePalette;
use crate::ui::components::button::{glass_button, icon_button, icon_svg, toggle_switch};
use crate::ui::components::glass_panel::{format_badge, glass_card};
use crate::ui::components::slider::interactive_slider;
use gpui::{div, prelude::*, px, Context, IntoElement};

pub fn render_settings_view(
    app: &SonydyApp,
    palette: &ThemePalette,
    cx: &mut Context<SonydyApp>,
) -> impl IntoElement {
    let scale = app.font_scale();
    let s = &app.settings;

    // 1. Cartes de prévisualisation des 3 thèmes natifs
    let mut theme_row = div().flex().gap(px(12.0));
    for theme_id in ThemeId::ALL {
        let active = s.theme == theme_id;
        let (bg, surface, accent, line) = ThemePalette::preview_swatch(theme_id);
        let border_strong = palette.border_strong;
        theme_row = theme_row.child(
            div()
                .id(("theme-opt", theme_id as usize))
                .flex_1()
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
                    this.set_theme(theme_id);
                    cx.notify();
                }))
                // Mini aperçu graphique du thème
                .child(
                    div()
                        .h(px(78.0))
                        .p(px(8.0))
                        .rounded(px(10.0))
                        .bg(bg)
                        .border_1()
                        .border_color(palette.border)
                        .flex()
                        .gap(px(6.0))
                        .child(
                            div()
                                .w(px(58.0))
                                .h_full()
                                .p(px(6.0))
                                .rounded(px(6.0))
                                .bg(surface)
                                .flex()
                                .flex_col()
                                .gap(px(5.0))
                                .child(div().w(px(30.0)).h(px(5.0)).rounded(px(99.0)).bg(accent))
                                .child(div().w_full().h(px(4.5)).rounded(px(99.0)).bg(line))
                                .child(div().w(px(34.0)).h(px(4.5)).rounded(px(99.0)).bg(line)),
                        )
                        .child(
                            div()
                                .flex_1()
                                .h_full()
                                .p(px(6.0))
                                .flex()
                                .flex_col()
                                .gap(px(5.0))
                                .child(div().w(px(64.0)).h(px(5.0)).rounded(px(99.0)).bg(line))
                                .child(div().w_full().h(px(4.5)).rounded(px(99.0)).bg(line))
                                .child(
                                    div()
                                        .mt_auto()
                                        .w_full()
                                        .h(px(15.0))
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

    // 2. Pastilles de couleur d'accent
    let mut accent_row = div().flex().flex_wrap().gap(px(8.0));
    for preset in AccentPreset::ALL {
        let active = s.accent == preset;
        let dot_color = ThemePalette::accent_swatch(preset, palette.is_dark, palette.accent);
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
                    this.set_accent(preset);
                    cx.notify();
                }))
                .child(div().size(px(12.0)).rounded(px(999.0)).bg(dot_color))
                .child(
                    div()
                        .text_size(px(12.8))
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

    // 3. Slider opacité du verre (50% -> 96%)
    let opacity_ratio = ((s.glass_opacity as f32 - 50.0) / 46.0).clamp(0.0, 1.0);
    let opacity_handle = cx.entity().clone();

    // 4. Périphériques audio CPAL
    let mut devices_row = div().flex().flex_wrap().gap(px(8.0));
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
                this.select_output_device(None);
                cx.notify();
            }))
            .child("Sortie système par défaut"),
    );

    for (idx, dev_name) in app.output_devices.iter().enumerate() {
        let active = s.output_device.as_deref() == Some(dev_name.as_str());
        let chosen = dev_name.clone();
        devices_row = devices_row.child(
            div()
                .id(("dev-opt", idx))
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
                    this.select_output_device(Some(chosen.clone()));
                    cx.notify();
                }))
                .child(dev_name.clone()),
        );
    }

    // 5. Badges formats audio
    let mut format_chips = div().flex().flex_wrap().gap(px(6.0));
    for badge in SUPPORTED_FORMAT_BADGES {
        format_chips = format_chips.child(format_badge(*badge, palette));
    }

    // 6. Liste des dossiers surveillés
    let mut folders_list = div().flex().flex_col().gap(px(6.0));
    if s.library_folders.is_empty() {
        folders_list = folders_list.child(
            div()
                .py(px(8.0))
                .text_size(px(13.0))
                .text_color(palette.text_muted)
                .child("Aucun dossier ajouté. Cliquez sur « Ajouter un dossier » ci-dessous."),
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
                                    .text_size(px(13.0))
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
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.remove_library_folder(idx);
                            cx.notify();
                        })),
                    ),
            );
        }
    }

    let setting_row = |title: &'static str, hint: &'static str, control: gpui::AnyElement| {
        div()
            .py(px(10.0))
            .border_t_1()
            .border_color(palette.border)
            .flex()
            .items_center()
            .justify_between()
            .gap(px(18.0))
            .child(
                div()
                    .flex_1()
                    .flex()
                    .flex_col()
                    .gap(px(2.0))
                    .child(
                        div()
                            .text_size(px(14.0 * scale))
                            .font_weight(gpui::FontWeight::MEDIUM)
                            .text_color(palette.text_primary)
                            .child(title),
                    )
                    .child(
                        div()
                            .text_size(px(12.3))
                            .text_color(palette.text_secondary)
                            .child(hint),
                    ),
            )
            .child(control)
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
            .text_size(px(12.5))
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

    div()
        .flex()
        .flex_col()
        .gap(px(20.0))
        // En-tête Paramètres
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(4.0))
                .child(
                    div()
                        .text_size(px(11.5))
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(palette.accent)
                        .child("PERSONNALISATION"),
                )
                .child(
                    div()
                        .text_size(px(28.0 * scale))
                        .font_weight(gpui::FontWeight::BOLD)
                        .text_color(palette.text_primary)
                        .child("Paramètres"),
                )
                .child(
                    div()
                        .text_size(px(13.8 * scale))
                        .text_color(palette.text_secondary)
                        .child("Personnalisez l'apparence glassy, la sortie audio et vos dossiers musicaux en temps réel"),
                ),
        )
        // Carte 1 : Thèmes & Accent
        .child(
            glass_card(palette)
                .p(px(22.0))
                .flex()
                .flex_col()
                .gap(px(16.0))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(3.0))
                        .child(
                            div()
                                .text_size(px(16.5 * scale))
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .text_color(palette.text_primary)
                                .child("Thèmes visuels natifs"),
                        )
                        .child(
                            div()
                                .text_size(px(13.0))
                                .text_color(palette.text_secondary)
                                .child("Trois atmosphères verre natives, pensées pour le confort visuel."),
                        ),
                )
                .child(theme_row)
                .child(
                    div()
                        .pt(px(4.0))
                        .flex()
                        .flex_col()
                        .gap(px(8.0))
                        .child(
                            div()
                                .text_size(px(13.8 * scale))
                                .font_weight(gpui::FontWeight::MEDIUM)
                                .text_color(palette.text_primary)
                                .child("Couleur d'accent"),
                        )
                        .child(accent_row),
                ),
        )
        // Carte 2 : Matière verre & Ergonomie
        .child(
            glass_card(palette)
                .p(px(22.0))
                .flex()
                .flex_col()
                .gap(px(6.0))
                .child(
                    div()
                        .pb(px(8.0))
                        .flex()
                        .flex_col()
                        .gap(px(3.0))
                        .child(
                            div()
                                .text_size(px(16.5 * scale))
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .text_color(palette.text_primary)
                                .child("Matière verre & ergonomie"),
                        )
                        .child(
                            div()
                                .text_size(px(13.0))
                                .text_color(palette.text_secondary)
                                .child("Ajustez la translucidité des surfaces GPUI et le rythme visuel."),
                        ),
                )
                .child(setting_row(
                    "Opacité des surfaces verre",
                    "Contrôle la densité des cartes et du dock lecteur",
                    div()
                        .w(px(210.0))
                        .flex()
                        .items_center()
                        .gap(px(10.0))
                        .child(div().flex_1().child(interactive_slider(
                            "opt-glass-opacity",
                            opacity_ratio,
                            palette,
                            move |r, _, cx| {
                                opacity_handle.update(cx, |this, cx| {
                                    let pct = (50.0 + r * 46.0).round() as u8;
                                    this.set_glass_opacity(pct);
                                    cx.notify();
                                });
                            },
                        )))
                        .child(
                            div()
                                .w(px(38.0))
                                .text_size(px(12.5))
                                .text_color(palette.text_secondary)
                                .flex()
                                .justify_end()
                                .child(format!("{}%", s.glass_opacity)),
                        )
                        .into_any_element(),
                ))
                .child(setting_row(
                    "Halo ambiant selon la pochette",
                    "Diffuse très doucement les teintes de l'album actif derrière le verre",
                    toggle_switch("opt-ambient", s.ambient_glow, palette)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.toggle_ambient_glow();
                            cx.notify();
                        }))
                        .into_any_element(),
                ))
                .child(setting_row(
                    "Transparence native de la fenêtre",
                    "Active le verre compositeur (Wayland / KDE / Hyprland)",
                    toggle_switch("opt-win-glass", s.window_transparency, palette)
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.toggle_window_transparency(window);
                            cx.notify();
                        }))
                        .into_any_element(),
                ))
                .child(setting_row(
                    "Densité des listes",
                    "Choisissez entre une lecture très aérée ou plus compacte",
                    div()
                        .flex()
                        .gap(px(6.0))
                        .child(
                            pill_choice("dens-airy", ListDensity::Airy.label(), s.density == ListDensity::Airy)
                                .on_click(cx.listener(|this, _, _, cx| {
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
                                this.set_density(ListDensity::Compact);
                                cx.notify();
                            })),
                        )
                        .into_any_element(),
                ))
                .child(setting_row(
                    "Taille de typographie",
                    "Adapte la taille du texte à votre confort de lecture",
                    div()
                        .flex()
                        .gap(px(6.0))
                        .child(
                            pill_choice(
                                "font-normal",
                                FontScale::Normal.label(),
                                s.font_scale == FontScale::Normal,
                            )
                            .on_click(cx.listener(|this, _, _, cx| {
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
                                this.set_font_scale(FontScale::Large);
                                cx.notify();
                            })),
                        )
                        .into_any_element(),
                ))
                .child(setting_row(
                    "Afficher les badges de format audio",
                    "Affiche FLAC, OPUS, WAV, ALAC à côté de chaque morceau",
                    toggle_switch("opt-formats", s.show_format_badges, palette)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.toggle_format_badges();
                            cx.notify();
                        }))
                        .into_any_element(),
                )),
        )
        // Carte 3 : Audio & Formats
        .child(
            glass_card(palette)
                .p(px(22.0))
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
                                .flex()
                                .flex_col()
                                .gap(px(3.0))
                                .child(
                                    div()
                                        .text_size(px(16.5 * scale))
                                        .font_weight(gpui::FontWeight::SEMIBOLD)
                                        .text_color(palette.text_primary)
                                        .child("Moteur audio & formats"),
                                )
                                .child(
                                    div()
                                        .text_size(px(13.0))
                                        .text_color(palette.text_secondary)
                                        .child(format!(
                                            "Sortie active : {}",
                                            app.playback.active_device
                                        )),
                                ),
                        )
                        .child(
                            glass_button(
                                "opt-refresh-dev",
                                Some("icons/refresh.svg"),
                                "Actualiser",
                                palette,
                            )
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.refresh_output_devices();
                                cx.notify();
                            })),
                        ),
                )
                .child(devices_row)
                .child(setting_row(
                    "Lecture sans coupure (Gapless)",
                    "Enchaîne les pistes d'un album sans blanc parasite",
                    toggle_switch("opt-gapless", s.gapless, palette)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.toggle_gapless();
                            cx.notify();
                        }))
                        .into_any_element(),
                ))
                .child(setting_row(
                    "Rééchantillonnage haute précision (Rubato)",
                    "Interpolation Sinc haute fidélité pour 44.1 / 48 / 96 / 192 kHz",
                    toggle_switch("opt-resample", s.high_precision_resampling, palette)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.toggle_resampling();
                            cx.notify();
                        }))
                        .into_any_element(),
                ))
                .child(
                    div()
                        .pt(px(4.0))
                        .flex()
                        .flex_col()
                        .gap(px(8.0))
                        .child(
                            div()
                                .text_size(px(12.5))
                                .text_color(palette.text_secondary)
                                .child("Formats audio supportés :"),
                        )
                        .child(format_chips),
                ),
        )
        // Carte 4 : Bibliothèque & Dossiers
        .child(
            glass_card(palette)
                .p(px(22.0))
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
                                .text_size(px(16.5 * scale))
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .text_color(palette.text_primary)
                                .child("Bibliothèque locale"),
                        )
                        .child(
                            div()
                                .text_size(px(13.0))
                                .text_color(palette.text_secondary)
                                .child("Dossiers indexés automatiquement et surveillés en arrière-plan."),
                        ),
                )
                .child(folders_list)
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap(px(8.0))
                        .child(
                            glass_button(
                                "opt-add-folder",
                                Some("icons/folder.svg"),
                                "Ajouter un dossier",
                                palette,
                            )
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.pick_and_add_folder();
                                cx.notify();
                            })),
                        )
                        .child(
                            glass_button(
                                "opt-add-files",
                                Some("icons/plus.svg"),
                                "Importer des fichiers",
                                palette,
                            )
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.pick_and_add_files();
                                cx.notify();
                            })),
                        )
                        .child(
                            glass_button(
                                "opt-rescan",
                                Some("icons/refresh.svg"),
                                if app.is_scanning {
                                    "Analyse en cours…"
                                } else {
                                    "Rescanner la bibliothèque"
                                },
                                palette,
                            )
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.trigger_rescan(true);
                                cx.notify();
                            })),
                        ),
                )
                .child(setting_row(
                    "Surveillance automatique des dossiers",
                    "Détecte instantanément l'ajout ou la suppression de morceaux (notify)",
                    toggle_switch("opt-watch", s.watch_folders, palette)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.toggle_watch_folders();
                            cx.notify();
                        }))
                        .into_any_element(),
                )),
        )
}
