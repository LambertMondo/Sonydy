use super::{
    artwork::artwork_box,
    button::{glass_button, icon_button, primary_button},
};
use crate::{
    app::{ActiveInput, ActiveView, ModalState, SonydyApp},
    library::metadata::{Draft, labels},
    theme::{ThemePalette, rgba_u8},
};
use gpui::{
    prelude::*, div, px, relative, uniform_list, Context, AnyElement, Animation, AnimationExt,
    ease_out_quint,
};
use std::{rc::Rc, time::Duration};

fn artist_key(name: &str) -> String {
    name.trim().trim_end_matches(" - Topic").to_lowercase()
}
impl SonydyApp {
    fn sheet(&mut self, state: ModalState) {
        self.active_input = ActiveInput::None;
        self.modal = state;
        self.modal_anim_epoch = self.modal_anim_epoch.wrapping_add(1);
    }
    pub fn track_artist_sheet(&mut self, id: i64) {
        if let Some(name) = self.track_by_id(id).map(|t| t.artist.clone()) {
            self.artist_sheet(&name);
        }
    }
    pub fn artist_sheet(&mut self, name: &str) {
        let key = artist_key(name);
        let ids = self
            .tracks
            .iter()
            .filter(|t| {
                artist_key(&t.artist) == key
                    || t.album_artist
                        .as_deref()
                        .is_some_and(|v| artist_key(v) == key)
            })
            .map(|t| t.id)
            .collect();
        self.sheet(ModalState::Titles {
            name: crate::i18n::artist(name.trim_end_matches(" - Topic")).into(),
            artist: true,
            ids: Rc::new(ids),
        });
    }
    pub fn album_sheet(&mut self, key: &str) {
        if let Some(a) = self.albums.iter().find(|a| a.key == key) {
            self.sheet(ModalState::Titles {
                name: crate::i18n::album(&a.title).to_owned(),
                artist: false,
                ids: Rc::new(a.track_ids.clone()),
            });
        }
    }
    pub fn edit_track(&mut self, id: i64) {
        if let Some(t) = self.track_by_id(id) {
            self.sheet(ModalState::Metadata {
                draft: Box::new(Draft::new(t)),
                saving: false,
            });
            self.active_input = ActiveInput::Metadata(0);
        }
    }
    fn save_metadata(&mut self, cx: &mut Context<Self>) {
        let ModalState::Metadata { draft, saving } = &mut self.modal else {
            return;
        };
        if *saving || !draft.changed() {
            return;
        }
        *saving = true;
        let draft = draft.clone();
        let id = draft.id;
        let db = self.db.clone();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { draft.save().and_then(|track| db.upsert_track(&track)) })
                .await;
            let _ = this.update(cx, |app, cx| {
                let editing = matches!(&app.modal, ModalState::Metadata{draft,..} if draft.id==id);
                match result {
                    Ok(_) => {
                        let old = app.track_by_id(id).map(|t| t.album_key());
                        app.reload_library_from_db();
                        app.push_mpris_update();
                        if let ActiveView::AlbumDetail(key) = &app.active_view
                            && Some(key) == old.as_ref()
                            && let Some(track) = app.track_by_id(id)
                        {
                            app.active_view = ActiveView::AlbumDetail(track.album_key());
                        }
                        if editing {
                            app.sheet(ModalState::None);
                        }
                        app.show_toast(crate::i18n::tr("Métadonnées enregistrées dans le fichier", "Metadata saved to the file"));
                    }
                    Err(e) => {
                        if editing && let ModalState::Metadata { saving, .. } = &mut app.modal {
                            *saving = false;
                        }
                        app.show_toast(crate::tf!("Échec de l’enregistrement · {e}", "Could not save · {e}"));
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }
}

pub fn render(
    app: &SonydyApp,
    radius: f32,
    p: &ThemePalette,
    cx: &mut Context<SonydyApp>,
) -> AnyElement {
    let saving = matches!(app.modal, ModalState::Metadata { saving: true, .. });
    let editor = matches!(app.modal, ModalState::Metadata { .. });
    let mut card = div()
        .id("music-sheet")
        .occlude()
        .rounded_t(px(24.))
        .border_1()
        .border_color(p.border_strong)
        .bg(p.surface)
        .w_full()
        .max_w(px(if editor { 520. } else { 660. }))
        .max_h(relative(0.96))
        .p(px(16.))
        .flex()
        .flex_col()
        .gap(px(10.))
        .overflow_hidden()
        .on_click(|_, _, cx| cx.stop_propagation());
    let close = icon_button(
        "sheet-close",
        "icons/close.svg",
        16.,
        34.,
        p.text_secondary,
        p,
    )
    .on_click(cx.listener(move |this, _, _, cx| {
        cx.stop_propagation();
        if !saving {
            this.sheet(ModalState::None);
            cx.notify();
        }
    }));
    match &app.modal {
        ModalState::Titles { name, artist, ids } => {
            let queue = ids.clone();
            let palette = *p;
            let label = name.clone();
            let songs = ids.clone();
            let list = uniform_list(
                ("sheet-results", app.modal_anim_epoch),
                ids.len(),
                cx.processor(move |this, range: std::ops::Range<usize>, _, cx| {
                    let p = &palette;
                    range
                        .filter_map(|idx| {
                            let id = queue[idx];
                            let track = this.track_by_id(id)?;
                            let q = queue.clone();
                            let context = label.clone();
                            let hover = p.surface_hover;
                            Some(
                                div()
                                    .id(("sheet-track", idx))
                                    .h(px(58.))
                                    .rounded(px(10.))
                                    .px(px(6.))
                                    .flex()
                                    .items_center()
                                    .gap(px(10.))
                                    .cursor_pointer()
                                    .hover(move |s| s.bg(hover))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        cx.stop_propagation();
                                        this.play_track_with_context(
                                            id,
                                            Some((*q).clone()),
                                            context.clone(),
                                        );
                                        this.sheet(ModalState::None);
                                        cx.notify();
                                    }))
                                    .child(artwork_box(
                                        track.artwork_path.as_ref(),
                                        &track.album,
                                        40.,
                                        7.,
                                        p,
                                    ))
                                    .child(
                                        div()
                                            .min_w_0()
                                            .flex_1()
                                            .flex()
                                            .flex_col()
                                            .child(
                                                div()
                                                    .truncate()
                                                    .font_weight(gpui::FontWeight::BOLD)
                                                    .text_size(px(14.))
                                                    .text_color(
                                                        if this.current_track_id == Some(id) {
                                                            p.accent
                                                        } else {
                                                            p.text_primary
                                                        },
                                                    )
                                                    .child(crate::i18n::title(&track.title).to_owned()),
                                            )
                                            .child(
                                                div()
                                                    .truncate()
                                                    .text_size(px(12.))
                                                    .text_color(p.text_secondary)
                                                    .child(track.display_subtitle(true, " · ")),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(12.))
                                            .text_color(p.text_secondary)
                                            .child(track.duration_formatted()),
                                    )
                                    .child(
                                        icon_button(
                                            ("sheet-edit", idx),
                                            "icons/edit.svg",
                                            15.,
                                            32.,
                                            p.text_secondary,
                                            p,
                                        )
                                        .on_click(
                                            cx.listener(move |this, _, _, cx| {
                                                cx.stop_propagation();
                                                this.edit_track(id);
                                                cx.notify();
                                            }),
                                        ),
                                    ),
                            )
                        })
                        .collect::<Vec<_>>()
                }),
            )
            .w_full()
            .flex_1()
            .min_h_0();
            let context = name.clone();
            card = card
                .h(px(112. + 58. * ids.len() as f32))
                .max_h(relative(0.78))
                .child(
                    div()
                        .w(px(38.))
                        .h(px(4.))
                        .mx_auto()
                        .rounded_full()
                        .bg(p.border_strong),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(10.))
                        .child(
                            div()
                                .min_w_0()
                                .flex_1()
                                .flex()
                                .flex_col()
                                .child(div().text_size(px(12.)).text_color(p.text_secondary).child(
                                    crate::tf!("{} · {} titre{}", "{} · {} track{}",
                                        if *artist { crate::i18n::tr("Artiste", "Artist") } else { "Album" },
                                        ids.len(),
                                        if ids.len() == 1 { "" } else { "s" }
                                    ),
                                ))
                                .child(
                                    div()
                                        .truncate()
                                        .text_size(px(21.))
                                        .font_weight(gpui::FontWeight::EXTRA_BOLD)
                                        .child(name.clone()),
                                ),
                        )
                        .child(
                            primary_button("sheet-play", Some("icons/play.svg"), crate::i18n::tr("Lire", "Play"), p)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    cx.stop_propagation();
                                    if let Some(&id) = songs.first() {
                                        this.play_track_with_context(
                                            id,
                                            Some((*songs).clone()),
                                            context.clone(),
                                        );
                                        this.sheet(ModalState::None);
                                        cx.notify();
                                    }
                                })),
                        )
                        .child(close),
                )
                .child(list);
        }
        ModalState::Metadata { draft, .. } => {
            let cover = draft.preview.as_ref().or_else(|| {
                app.track_by_id(draft.id)
                    .and_then(|t| t.artwork_path.as_ref())
            });
            card = card
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .text_size(px(20.))
                                .font_weight(gpui::FontWeight::EXTRA_BOLD)
                                .child(crate::i18n::tr("Modifier le morceau", "Edit track")),
                        )
                        .child(close),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(12.))
                        .child(artwork_box(cover, &draft.values[0], 68., 10., p))
                        .child(
                            glass_button(
                                "choose-cover",
                                Some("icons/folder.svg"),
                                crate::i18n::tr("Changer la pochette", "Change cover"),
                                p,
                            )
                            .on_click(cx.listener(
                                move |this, _, _, cx| {
                                    cx.stop_propagation();
                                    if saving {
                                        return;
                                    }
                                    if let Some(file) = rfd::FileDialog::new()
                                        .add_filter(crate::i18n::tr("Pochette", "Cover"), &["jpg", "jpeg", "png"])
                                        .pick_file()
                                    {
                                        match std::fs::read(file).ok().and_then(|bytes| {
                                            crate::library::artwork::cache_artwork_bytes(&bytes)
                                                .map(|art| (art, bytes))
                                        }) {
                                            Some((art, bytes)) => {
                                                if let ModalState::Metadata { draft, .. } =
                                                    &mut this.modal
                                                {
                                                    draft.preview = Some(art.cached_path);
                                                    draft.cover = Some(bytes.into());
                                                }
                                            }
                                            None => {
                                                this.show_toast(crate::i18n::tr("Impossible de lire cette image", "Could not read this image"))
                                            }
                                        }
                                        cx.notify();
                                    }
                                },
                            )),
                        ),
                );
            for indices in [&[0][..], &[1][..], &[2][..], &[3, 4][..], &[5, 6, 7][..]] {
                let mut row = div().flex().gap(px(8.));
                for &i in indices {
                    let active = app.active_input == ActiveInput::Metadata(i);
                    let selected = active && draft.selected;
                    let value = &draft.values[i];
                    row = row.child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap(px(3.))
                            .child(
                                div()
                                    .text_size(px(11.5))
                                    .text_color(p.text_secondary)
                                    .child(labels()[i]),
                            )
                            .child(
                                div()
                                    .id(("tag-field", i))
                                    .cursor_text()
                                    .rounded(px(9.))
                                    .border_1()
                                    .border_color(if active { p.accent } else { p.border })
                                    .bg(if selected {
                                        p.accent_soft
                                    } else {
                                        p.surface_elevated
                                    })
                                    .h(px(34.))
                                    .flex()
                                    .items_center()
                                    .px(px(9.))
                                    .text_size(px(13.))
                                    .child(div().truncate().child(if active && !selected {
                                        format!("{value}│")
                                    } else {
                                        value.clone()
                                    }))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        cx.stop_propagation();
                                        if !saving {
                                            this.active_input = ActiveInput::Metadata(i);
                                            if let ModalState::Metadata { draft, .. } =
                                                &mut this.modal
                                            {
                                                draft.selected = false;
                                            }
                                            cx.notify();
                                        }
                                    })),
                            ),
                    );
                }
                card = card.child(row);
            }
            let enabled = draft.changed() && !saving;
            card = card
                .child(
                    div()
                        .text_size(px(12.))
                        .text_color(p.text_secondary)
                        .child(crate::i18n::tr("Les modifications seront écrites dans le fichier audio.", "Changes will be written to the audio file.")),
                )
                .child(
                    div()
                        .flex()
                        .justify_end()
                        .gap(px(8.))
                        .child(glass_button("cancel-tags", None, crate::i18n::tr("Annuler", "Cancel"), p).on_click(
                            cx.listener(move |this, _, _, cx| {
                                cx.stop_propagation();
                                if !saving {
                                    this.sheet(ModalState::None);
                                    cx.notify();
                                }
                            }),
                        ))
                        .child(
                            primary_button(
                                "save-tags",
                                Some("icons/check.svg"),
                                if saving {
                                    crate::i18n::tr("Enregistrement…", "Saving…")
                                } else {
                                    crate::i18n::tr("Enregistrer", "Save")
                                },
                                p,
                            )
                            .when(!enabled, |d| d.opacity(0.48))
                            .on_click(cx.listener(
                                move |this, _, _, cx| {
                                    cx.stop_propagation();
                                    if enabled {
                                        this.save_metadata(cx);
                                        cx.notify();
                                    }
                                },
                            )),
                        ),
                );
        }
        _ => unreachable!(),
    }
    div()
        .id("music-overlay")
        .absolute()
        .inset_0()
        .rounded(px(radius))
        .occlude()
        .bg(rgba_u8(5, 7, 12, 0.44))
        .flex()
        .justify_center()
        .items_end()
        .on_click(cx.listener(move |this, _, _, cx| {
            cx.stop_propagation();
            if !editor {
                this.sheet(ModalState::None);
                cx.notify();
            }
        }))
        .child(card.with_animation(
            ("music-sheet-rise", app.modal_anim_epoch),
            Animation::new(Duration::from_millis(220)).with_easing(ease_out_quint()),
            |d, t| d.opacity(t).mb(px(-90. * (1. - t))),
        ))
        .into_any_element()
}
