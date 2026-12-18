use crate::app::{ActiveInput, ModalState, SonydyApp};
use crate::theme::{rgba_u8, Radii, ThemePalette};
use crate::ui::components::button::{
    danger_primary_button, glass_button, icon_button, icon_svg, primary_button, sonydy_brand_mark,
    text_button, tinted_button,
};
use crate::ui::components::glass_panel::glass_elevated;
use crate::ui::layout::LayoutMode;
use gpui::{div, ease_out_quint, prelude::*, px, Animation, AnimationExt, AnyElement, Context};
use std::time::Duration;

pub const KEYBOARD_SHORTCUTS: &[(&str, &str)] = &[
    ("Espace", "Lecture / Pause"),
    ("Ctrl+K", "Rechercher"),
    ("← / →", "Reculer / Avancer 5 s"),
    ("Shift+← / →", "Piste préc. / suiv."),
    ("↑ / ↓", "Volume + / −"),
    ("M", "Couper / Rétablir le son"),
    ("Échap", "Fermer vue / fenêtre"),
    ("?", "Afficher les raccourcis"),
];

pub fn render_modals(
    app: &SonydyApp,
    layout: LayoutMode,
    window_rounding: f32,
    palette: &ThemePalette,
    cx: &mut Context<SonydyApp>,
) -> Option<AnyElement> {
    let form_width = if layout == LayoutMode::Mobile {
        328.0
    } else {
        420.0
    };
    let choice_width = if layout == LayoutMode::Mobile {
        328.0
    } else {
        396.0
    };

    match &app.modal {
        ModalState::None => None,
        ModalState::Titles{..}|ModalState::Metadata{..}=>Some(super::track_sheet::render(app,window_rounding,palette,cx)),
        ModalState::CreatePlaylist {
            name,
            description,
            pending_track_id: _,
        }
        | ModalState::EditPlaylist {
            name,
            description,
            playlist_id: _,
        } => {
            let is_edit = matches!(&app.modal, ModalState::EditPlaylist { .. });
            let pending_note = if let ModalState::CreatePlaylist {
                pending_track_id: Some(tid),
                ..
            } = &app.modal
            {
                app.track_by_id(*tid)
                    .map(|t| format!("« {} » y sera ajouté automatiquement.", t.title))
            } else {
                None
            };
            let title_text = if is_edit {
                "Modifier la playlist"
            } else {
                "Nouvelle playlist"
            };
            let submit_text = if is_edit { "Enregistrer" } else { "Créer" };

            let name_active = app.active_input == ActiveInput::NewPlaylistName;
            let desc_active = app.active_input == ActiveInput::NewPlaylistDesc;
            let name_display = if name.is_empty() && !name_active {
                "Ex : Matins tranquilles".to_string()
            } else if name_active {
                format!("{name}|")
            } else {
                name.clone()
            };
            let desc_display = if description.is_empty() && !desc_active {
                "Ambiance, moment d'écoute…".to_string()
            } else if desc_active {
                format!("{description}|")
            } else {
                description.clone()
            };
            let name_empty = name.is_empty() && !name_active;
            let desc_empty = description.is_empty() && !desc_active;

            Some(
                div()
                    .id("modal-backdrop-create")
                    .occlude()
                    .absolute()
                    .inset_0()
                    .rounded(px(window_rounding))
                    .bg(rgba_u8(10, 10, 14, 0.56))
                    .flex()
                    .items_center()
                    .justify_center()
                    .on_click(cx.listener(|this, _, _, cx| {
                        cx.stop_propagation();
                        this.modal = ModalState::None;
                        this.active_input = ActiveInput::None;
                        cx.notify();
                    }))
                    .child(
                        glass_elevated(palette)
                            .id("modal-create-card")
                            .occlude()
                            .w(px(form_width))
                            .rounded(px(Radii::MODAL))
                            .p(px(22.0))
                            .flex()
                            .flex_col()
                            .gap(px(16.0))
                            .on_click(|_, _, cx| {
                                cx.stop_propagation();
                            })
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .child(
                                        div()
                                            .text_size(px(17.0))
                                            .font_weight(gpui::FontWeight::SEMIBOLD)
                                            .text_color(palette.text_primary)
                                            .child(title_text),
                                    )
                                    .child(
                                        icon_button(
                                            "modal-close-create",
                                            "icons/close.svg",
                                            15.0,
                                            30.0,
                                            palette.text_secondary,
                                            palette,
                                        )
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            cx.stop_propagation();
                                            this.modal = ModalState::None;
                                            this.active_input = ActiveInput::None;
                                            cx.notify();
                                        })),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(6.0))
                                    .child(
                                        div()
                                            .text_size(px(13.0))
                                            .font_weight(gpui::FontWeight::MEDIUM)
                                            .text_color(palette.text_secondary)
                                            .child("Nom de la playlist"),
                                    )
                                    .child(
                                        div()
                                            .id("input-pl-name")
                                            .h(px(40.0))
                                            .px(px(12.0))
                                            .rounded(px(10.0))
                                            .bg(palette.surface_subtle)
                                            .border_1()
                                            .border_color(if name_active {
                                                palette.accent
                                            } else {
                                                palette.border_strong
                                            })
                                            .flex()
                                            .items_center()
                                            .text_size(px(14.0))
                                            .text_color(if name_empty {
                                                palette.text_muted
                                            } else {
                                                palette.text_primary
                                            })
                                            .cursor_text()
                                            .on_click(cx.listener(|this, _, window, cx| {
                                                cx.stop_propagation();
                                                this.focus_handle.focus(window);
                                                this.active_input = ActiveInput::NewPlaylistName;
                                                cx.notify();
                                            }))
                                            .child(name_display),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(6.0))
                                    .child(
                                        div()
                                            .text_size(px(13.0))
                                            .font_weight(gpui::FontWeight::MEDIUM)
                                            .text_color(palette.text_secondary)
                                            .child("Description (optionnelle)"),
                                    )
                                    .child(
                                        div()
                                            .id("input-pl-desc")
                                            .h(px(40.0))
                                            .px(px(12.0))
                                            .rounded(px(10.0))
                                            .bg(palette.surface_subtle)
                                            .border_1()
                                            .border_color(if desc_active {
                                                palette.accent
                                            } else {
                                                palette.border_strong
                                            })
                                            .flex()
                                            .items_center()
                                            .text_size(px(14.0))
                                            .text_color(if desc_empty {
                                                palette.text_muted
                                            } else {
                                                palette.text_primary
                                            })
                                            .cursor_text()
                                            .on_click(cx.listener(|this, _, window, cx| {
                                                cx.stop_propagation();
                                                this.focus_handle.focus(window);
                                                this.active_input = ActiveInput::NewPlaylistDesc;
                                                cx.notify();
                                            }))
                                            .child(desc_display),
                                    ),
                            )
                            .when_some(pending_note, |d, note| {
                                d.child(
                                    div()
                                        .text_size(px(12.2))
                                        .font_weight(gpui::FontWeight::MEDIUM)
                                        .text_color(palette.accent)
                                        .child(note),
                                )
                            })
                            .child(
                                div()
                                    .flex()
                                    .justify_end()
                                    .gap(px(8.0))
                                    .child(
                                        text_button("modal-cancel-create", "Annuler", palette)
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                cx.stop_propagation();
                                                this.modal = ModalState::None;
                                                this.active_input = ActiveInput::None;
                                                cx.notify();
                                            })),
                                    )
                                    .child(
                                        primary_button(
                                            "modal-submit-create",
                                            None,
                                            submit_text,
                                            palette,
                                        )
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            cx.stop_propagation();
                                            this.submit_create_playlist();
                                            cx.notify();
                                        })),
                                    ),
                            )
                            .with_animation(
                                ("modal-create-enter", app.modal_anim_epoch),
                                Animation::new(Duration::from_millis(190))
                                    .with_easing(ease_out_quint()),
                                |el, t| el.opacity(0.2 + 0.8 * t).mt(px((1.0 - t) * 14.0)),
                            ),
                    )
                    .into_any_element(),
            )
        }
        ModalState::ConfirmDeletePlaylist {
            playlist_id,
            name,
            track_count,
        } => {
            let pl_id = *playlist_id;
            let msg = format!(
                "La playlist « {name} » ({track_count} titre(s)) sera supprimée. Vos fichiers audio restent intacts dans votre bibliothèque."
            );
            Some(
                div()
                    .id("modal-backdrop-del-pl")
                    .occlude()
                    .absolute()
                    .inset_0()
                    .rounded(px(window_rounding))
                    .bg(rgba_u8(10, 10, 14, 0.56))
                    .flex()
                    .items_center()
                    .justify_center()
                    .on_click(cx.listener(|this, _, _, cx| {
                        cx.stop_propagation();
                        this.modal = ModalState::None;
                        cx.notify();
                    }))
                    .child(
                        glass_elevated(palette)
                            .id("modal-del-pl-card")
                            .occlude()
                            .w(px(choice_width))
                            .rounded(px(Radii::MODAL))
                            .p(px(22.0))
                            .flex()
                            .flex_col()
                            .gap(px(15.0))
                            .on_click(|_, _, cx| {
                                cx.stop_propagation();
                            })
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .child(
                                        div()
                                            .text_size(px(17.0))
                                            .font_weight(gpui::FontWeight::SEMIBOLD)
                                            .text_color(palette.text_primary)
                                            .child("Supprimer cette playlist ?"),
                                    )
                                    .child(
                                        icon_button(
                                            "modal-close-del",
                                            "icons/close.svg",
                                            15.0,
                                            30.0,
                                            palette.text_secondary,
                                            palette,
                                        )
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            cx.stop_propagation();
                                            this.modal = ModalState::None;
                                            cx.notify();
                                        })),
                                    ),
                            )
                            .child(
                                div()
                                    .text_size(px(13.5))
                                    .line_height(px(20.0))
                                    .text_color(palette.text_secondary)
                                    .child(msg),
                            )
                            .child(
                                div()
                                    .flex()
                                    .justify_end()
                                    .gap(px(8.0))
                                    .child(
                                        text_button("modal-cancel-del", "Annuler", palette)
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                cx.stop_propagation();
                                                this.modal = ModalState::None;
                                                cx.notify();
                                            })),
                                    )
                                    .child(
                                        danger_primary_button("modal-confirm-del", "Supprimer")
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                cx.stop_propagation();
                                                this.delete_playlist(pl_id);
                                                cx.notify();
                                            })),
                                    ),
                            )
                            .with_animation(
                                ("modal-del-enter", app.modal_anim_epoch),
                                Animation::new(Duration::from_millis(190))
                                    .with_easing(ease_out_quint()),
                                |el, t| el.opacity(0.2 + 0.8 * t).mt(px((1.0 - t) * 14.0)),
                            ),
                    )
                    .into_any_element(),
            )
        }
        ModalState::AddToPlaylist { track_id } => {
            let tid = *track_id;
            let track_label = app
                .track_by_id(tid)
                .map(|t| format!("{} — {}", t.title, t.artist))
                .unwrap_or_default();

            let mut list = div()
                .id("modal-add-pl-scroll")
                .max_h(px(270.0))
                .overflow_y_scroll()
                .flex()
                .flex_col()
                .gap(px(6.0));
            if app.playlists.is_empty() {
                list = list.child(
                    div()
                        .py(px(14.0))
                        .text_size(px(13.5))
                        .text_color(palette.text_secondary)
                        .child("Aucune playlist pour le moment."),
                );
            } else {
                for pl in &app.playlists {
                    let pl_id = pl.id;
                    let checked = pl.track_ids.contains(&tid);
                    let hover_bg = palette.surface_hover;
                    let accent = palette.accent;
                    list = list.child(
                        div()
                            .id(("pick-pl", pl_id as usize))
                            .px(px(12.0))
                            .py(px(10.0))
                            .rounded(px(10.0))
                            .bg(if checked {
                                palette.accent_soft
                            } else {
                                palette.surface_subtle
                            })
                            .border_1()
                            .border_color(if checked {
                                palette.tinted_border
                            } else {
                                palette.border
                            })
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(px(10.0))
                            .cursor_pointer()
                            .hover(move |s| s.bg(hover_bg).border_color(accent))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                cx.stop_propagation();
                                this.toggle_track_in_playlist(pl_id, tid);
                                cx.notify();
                            }))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .flex()
                                    .items_center()
                                    .gap(px(10.0))
                                    .child(
                                        div()
                                            .size(px(18.0))
                                            .flex_shrink_0()
                                            .rounded(px(5.0))
                                            .bg(if checked {
                                                palette.accent
                                            } else {
                                                palette.surface
                                            })
                                            .border_1()
                                            .border_color(if checked {
                                                palette.accent
                                            } else {
                                                palette.border_strong
                                            })
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .when(checked, |d| {
                                                d.child(icon_svg(
                                                    "icons/check.svg",
                                                    12.0,
                                                    palette.accent_contrast,
                                                ))
                                            }),
                                    )
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .truncate()
                                            .text_size(px(13.8))
                                            .font_weight(if checked {
                                                gpui::FontWeight::SEMIBOLD
                                            } else {
                                                gpui::FontWeight::MEDIUM
                                            })
                                            .text_color(palette.text_primary)
                                            .child(pl.name.clone()),
                                    ),
                            )
                            .child(
                                div()
                                    .flex_shrink_0()
                                    .text_size(px(12.0))
                                    .text_color(if checked {
                                        palette.accent
                                    } else {
                                        palette.text_muted
                                    })
                                    .child(format!("{} titres", pl.track_ids.len())),
                            ),
                    );
                }
            }

            Some(
                div()
                    .id("modal-backdrop-add")
                    .occlude()
                    .absolute()
                    .inset_0()
                    .rounded(px(window_rounding))
                    .bg(rgba_u8(10, 10, 14, 0.56))
                    .flex()
                    .items_center()
                    .justify_center()
                    .on_click(cx.listener(|this, _, _, cx| {
                        cx.stop_propagation();
                        this.modal = ModalState::None;
                        cx.notify();
                    }))
                    .child(
                        glass_elevated(palette)
                            .id("modal-add-card")
                            .occlude()
                            .w(px(choice_width))
                            .rounded(px(Radii::MODAL))
                            .p(px(22.0))
                            .flex()
                            .flex_col()
                            .gap(px(14.0))
                            .on_click(|_, _, cx| {
                                cx.stop_propagation();
                            })
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .child(
                                        div()
                                            .text_size(px(17.0))
                                            .font_weight(gpui::FontWeight::SEMIBOLD)
                                            .text_color(palette.text_primary)
                                            .child("Ajouter aux playlists"),
                                    )
                                    .child(
                                        icon_button(
                                            "modal-close-add",
                                            "icons/close.svg",
                                            15.0,
                                            30.0,
                                            palette.text_secondary,
                                            palette,
                                        )
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            cx.stop_propagation();
                                            this.modal = ModalState::None;
                                            cx.notify();
                                        })),
                                    ),
                            )
                            .child(
                                div()
                                    .text_size(px(13.0))
                                    .text_color(palette.text_secondary)
                                    .truncate()
                                    .child(track_label),
                            )
                            .child(list)
                            .child(
                                div()
                                    .flex()
                                    .justify_between()
                                    .items_center()
                                    .child(
                                        tinted_button(
                                            "modal-add-new-pl",
                                            Some("icons/plus.svg"),
                                            "Nouvelle",
                                            palette,
                                        )
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            cx.stop_propagation();
                                            this.open_create_playlist_with_track(tid);
                                            cx.notify();
                                        })),
                                    )
                                    .child(
                                        primary_button("modal-add-done", None, "Terminé", palette)
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                cx.stop_propagation();
                                                this.modal = ModalState::None;
                                                cx.notify();
                                            })),
                                    ),
                            )
                            .with_animation(
                                ("modal-add-enter", app.modal_anim_epoch),
                                Animation::new(Duration::from_millis(190))
                                    .with_easing(ease_out_quint()),
                                |el, t| el.opacity(0.2 + 0.8 * t).mt(px((1.0 - t) * 14.0)),
                            ),
                    )
                    .into_any_element(),
            )
        }
        ModalState::Shortcuts => {
            let mut rows = div().flex().flex_col().gap(px(6.0));
            for (keys, desc) in KEYBOARD_SHORTCUTS {
                rows = rows.child(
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
                        .gap(px(12.0))
                        .child(
                            div()
                                .text_size(px(13.2))
                                .text_color(palette.text_primary)
                                .child(*desc),
                        )
                        .child(
                            div()
                                .px(px(8.0))
                                .py(px(3.0))
                                .rounded(px(6.0))
                                .bg(palette.surface)
                                .border_1()
                                .border_color(palette.border_strong)
                                .text_size(px(11.6))
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .text_color(palette.accent)
                                .child(*keys),
                        ),
                );
            }

            Some(
                div()
                    .id("modal-backdrop-shortcuts")
                    .occlude()
                    .absolute()
                    .inset_0()
                    .rounded(px(window_rounding))
                    .bg(rgba_u8(10, 10, 14, 0.56))
                    .flex()
                    .items_center()
                    .justify_center()
                    .on_click(cx.listener(|this, _, _, cx| {
                        cx.stop_propagation();
                        this.modal = ModalState::None;
                        cx.notify();
                    }))
                    .child(
                        glass_elevated(palette)
                            .id("modal-shortcuts-card")
                            .occlude()
                            .w(px(form_width))
                            .rounded(px(Radii::MODAL))
                            .p(px(22.0))
                            .flex()
                            .flex_col()
                            .gap(px(14.0))
                            .on_click(|_, _, cx| {
                                cx.stop_propagation();
                            })
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap(px(8.0))
                                            .child(icon_svg("icons/help.svg", 17.0, palette.accent))
                                            .child(
                                                div()
                                                    .text_size(px(17.0))
                                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                                    .text_color(palette.text_primary)
                                                    .child("Raccourcis clavier"),
                                            ),
                                    )
                                    .child(
                                        icon_button(
                                            "modal-close-shortcuts",
                                            "icons/close.svg",
                                            15.0,
                                            30.0,
                                            palette.text_secondary,
                                            palette,
                                        )
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            cx.stop_propagation();
                                            this.modal = ModalState::None;
                                            cx.notify();
                                        })),
                                    ),
                            )
                            .child(rows)
                            .child(
                                div().flex().justify_end().child(
                                    primary_button("modal-shortcuts-ok", None, "Compris", palette)
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            cx.stop_propagation();
                                            this.modal = ModalState::None;
                                            cx.notify();
                                        })),
                                ),
                            )
                            .with_animation(
                                ("modal-shortcuts-enter", app.modal_anim_epoch),
                                Animation::new(Duration::from_millis(190))
                                    .with_easing(ease_out_quint()),
                                |el, t| el.opacity(0.2 + 0.8 * t).mt(px((1.0 - t) * 14.0)),
                            ),
                    )
                    .into_any_element(),
            )
        }
        ModalState::CloseConfirm { remember } => {
            let remember_checked = *remember;
            let hover_bg = palette.surface_hover;
            Some(
                div()
                    .id("modal-backdrop-close-confirm")
                    .occlude()
                    .absolute()
                    .inset_0()
                    .rounded(px(window_rounding))
                    .bg(rgba_u8(10, 10, 14, 0.56))
                    .flex()
                    .items_center()
                    .justify_center()
                    .on_click(cx.listener(|this, _, _, cx| {
                        cx.stop_propagation();
                        this.modal = ModalState::None;
                        cx.notify();
                    }))
                    .child(
                        glass_elevated(palette)
                            .id("modal-close-confirm-card")
                            .occlude()
                            .w(px(form_width))
                            .rounded(px(Radii::MODAL))
                            .p(px(22.0))
                            .flex()
                            .flex_col()
                            .gap(px(16.0))
                            .on_click(|_, _, cx| {
                                cx.stop_propagation();
                            })
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .gap(px(10.0))
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap(px(10.0))
                                            .child(sonydy_brand_mark(26.0, palette))
                                            .child(
                                                div()
                                                    .text_size(px(17.0))
                                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                                    .text_color(palette.text_primary)
                                                    .child("Fermer Sonydy"),
                                            ),
                                    )
                                    .child(
                                        icon_button(
                                            "modal-close-confirm-x",
                                            "icons/close.svg",
                                            15.0,
                                            30.0,
                                            palette.text_secondary,
                                            palette,
                                        )
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            cx.stop_propagation();
                                            this.modal = ModalState::None;
                                            cx.notify();
                                        })),
                                    ),
                            )
                            .child(
                                div()
                                    .text_size(px(13.6))
                                    .line_height(px(20.0))
                                    .text_color(palette.text_secondary)
                                    .child(
                                        "Voulez-vous maintenir Sonydy actif en arrière-plan dans la barre système pour continuer votre lecture ?",
                                    ),
                            )
                            .child(
                                div()
                                    .id("close-confirm-remember")
                                    .px(px(12.0))
                                    .py(px(10.0))
                                    .rounded(px(Radii::CARD))
                                    .bg(if remember_checked {
                                        palette.accent_soft
                                    } else {
                                        palette.surface_subtle
                                    })
                                    .border_1()
                                    .border_color(if remember_checked {
                                        palette.accent
                                    } else {
                                        palette.border
                                    })
                                    .flex()
                                    .items_center()
                                    .gap(px(10.0))
                                    .cursor_pointer()
                                    .hover(move |s| s.bg(hover_bg))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        cx.stop_propagation();
                                        if let ModalState::CloseConfirm { remember } =
                                            &mut this.modal
                                        {
                                            *remember = !*remember;
                                        }
                                        cx.notify();
                                    }))
                                    .child(
                                        div()
                                            .size(px(18.0))
                                            .flex_shrink_0()
                                            .rounded(px(5.0))
                                            .bg(if remember_checked {
                                                palette.accent
                                            } else {
                                                palette.surface
                                            })
                                            .border_1()
                                            .border_color(if remember_checked {
                                                palette.accent
                                            } else {
                                                palette.border_strong
                                            })
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .when(remember_checked, |d| {
                                                d.child(icon_svg(
                                                    "icons/check.svg",
                                                    12.0,
                                                    palette.accent_contrast,
                                                ))
                                            }),
                                    )
                                    .child(
                                        div()
                                            .flex_1()
                                            .flex()
                                            .flex_col()
                                            .gap(px(1.5))
                                            .child(
                                                div()
                                                    .text_size(px(13.2))
                                                    .font_weight(gpui::FontWeight::MEDIUM)
                                                    .text_color(palette.text_primary)
                                                    .child("Mémoriser mon choix"),
                                            )
                                            .child(
                                                div()
                                                    .text_size(px(11.6))
                                                    .text_color(palette.text_muted)
                                                    .child(
                                                        "Modifiable à tout moment dans Paramètres",
                                                    ),
                                            ),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_wrap()
                                    .items_center()
                                    .justify_between()
                                    .gap(px(8.0))
                                    .child(
                                        text_button("close-confirm-cancel", "Annuler", palette)
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                cx.stop_propagation();
                                                this.modal = ModalState::None;
                                                cx.notify();
                                            })),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap(px(8.0))
                                            .child(
                                                glass_button(
                                                    "close-confirm-quit",
                                                    None,
                                                    "Quitter",
                                                    palette,
                                                )
                                                .on_click(cx.listener(
                                                    move |this, _, window, cx| {
                                                        cx.stop_propagation();
                                                        this.confirm_close_choice(
                                                            false,
                                                            remember_checked,
                                                            window,
                                                            cx,
                                                        );
                                                    },
                                                )),
                                            )
                                            .child(
                                                primary_button(
                                                    "close-confirm-bg",
                                                    None,
                                                    "Arrière-plan",
                                                    palette,
                                                )
                                                .on_click(cx.listener(
                                                    move |this, _, window, cx| {
                                                        cx.stop_propagation();
                                                        this.confirm_close_choice(
                                                            true,
                                                            remember_checked,
                                                            window,
                                                            cx,
                                                        );
                                                    },
                                                )),
                                            ),
                                    ),
                            )
                            .with_animation(
                                ("modal-close-confirm-enter", app.modal_anim_epoch),
                                Animation::new(Duration::from_millis(190))
                                    .with_easing(ease_out_quint()),
                                |el, t| el.opacity(0.2 + 0.8 * t).mt(px((1.0 - t) * 14.0)),
                            ),
                    )
                    .into_any_element(),
            )
        }
    }
}
