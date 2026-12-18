use crate::{
    app::SonydyApp,
    i18n::{tr, Language},
    models::ThemeId,
    theme::ThemePalette,
    ui::components::button::{
        glass_button, icon_svg, primary_button, sonydy_bird, sonydy_logo, tinted_button,
    },
};
use gpui::{div, prelude::*, px, Context, FontWeight, Window};

#[derive(Default, PartialEq, Clone, Copy)]
pub enum Onboarding {
    #[default]
    Language,
    Theme,
    Music,
}

pub fn view(
    app: &SonydyApp,
    p: &ThemePalette,
    window: &mut Window,
    cx: &mut Context<SonydyApp>,
) -> impl IntoElement {
    use Onboarding::{Language as Welcome, Music, Theme};
    let compact = f32::from(window.viewport_size().width) < 540.;
    let step = app.onboarding;
    let (title,body)=match step {
        Welcome=>(tr("Bienvenue dans Sonydy","Welcome to Sonydy"),tr("Quelle langue souhaitez-vous utiliser ?","Which language would you like to use?")),
        Theme=>(tr("Choisissez votre thème","Choose your theme"),tr("Essayez les couleurs. Vous pourrez les modifier dans les paramètres.","Try a few colors. You can change them later in Settings.")),
        Music=>(tr("Où est votre musique ?","Where is your music?"),tr("Ajoutez un ou plusieurs dossiers. Sonydy lit vos fichiers sur cet appareil, sans les déplacer.","Add one or more folders. Sonydy plays your files locally and leaves them where they are.")),
    };
    let mut options = div().flex().flex_col().gap(px(8.)).w_full();
    match step {
        Welcome => {
            for (id, value, label) in [
                ("fr", Language::Fr, "Français"),
                ("en", Language::En, "English"),
            ] {
                let selected = value == app.settings.language;
                options = options.child(
                    glass_button(id, None, label, p)
                        .h(px(50.))
                        .justify_between()
                        .when(selected, |d| {
                            d.bg(p.accent_soft).border_color(p.accent).child(icon_svg(
                                "icons/check.svg",
                                16.,
                                p.accent,
                            ))
                        })
                        .on_click(cx.listener(move |app, _, _, cx| {
                            app.change_language(value);
                            cx.notify();
                        })),
                );
            }
        }
        Theme => {
            for pair in ThemeId::ALL.chunks(2) {
                let mut row = div().flex().gap(px(8.)).w_full();
                for &theme in pair {
                    let mut settings = app.settings.clone();
                    settings.theme = theme;
                    let sample = ThemePalette::resolve(&settings, None);
                    row = row.child(
                        div()
                            .id(("welcome-theme", theme as usize))
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .justify_center()
                            .items_center()
                            .gap(px(5.))
                            .h(px(58.))
                            .cursor_pointer()
                            .rounded(px(12.))
                            .border_2()
                            .border_color(if theme == app.settings.theme {
                                p.accent
                            } else {
                                p.border
                            })
                            .bg(sample.window_bg)
                            .text_color(sample.text_primary)
                            .text_size(px(if compact { 11.5 } else { 13. }))
                            .child(div().rounded_full().w(px(28.)).h(px(7.)).bg(sample.accent))
                            .child(theme.display_name())
                            .on_click(cx.listener(move |app, _, _, cx| {
                                app.settings.theme = theme;
                                app.persist_settings();
                                cx.notify();
                            })),
                    );
                }
                options = options.child(row);
            }
        }
        Music => {
            options = options.child(
                tinted_button(
                    "welcome-folders",
                    Some("icons/folder.svg"),
                    tr("Choisir des dossiers", "Choose folders"),
                    p,
                )
                .on_click(cx.listener(|app, _, _, cx| {
                    if let Some(paths) = rfd::FileDialog::new()
                        .set_title(tr("Dossiers de musique", "Music folders"))
                        .pick_folders()
                    {
                        for path in paths {
                            if !app.settings.library_folders.contains(&path) {
                                app.settings.library_folders.push(path);
                            }
                        }
                        app.persist_settings();
                        cx.notify();
                    }
                })),
            );
            let mut list = div().id("welcome-list").max_h(px(135.)).overflow_y_scroll();
            for (i, path) in app.settings.library_folders.iter().enumerate() {
                list = list.child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .text_size(px(13.))
                        .h(px(40.))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .child(path.display().to_string()),
                        )
                        .child(
                            glass_button(("remove-folder", i), None, tr("Retirer", "Remove"), p)
                                .on_click(cx.listener(move |app, _, _, cx| {
                                    app.settings.library_folders.remove(i);
                                    app.persist_settings();
                                    cx.notify();
                                })),
                        ),
                );
            }
            options = options.child(list);
        }
    }
    let mut progress = div().flex().gap(px(5.));
    for stage in [Welcome, Theme, Music] {
        progress = progress.child(
            div()
                .rounded_full()
                .w(px(24.))
                .h(px(4.))
                .bg(if stage == step {
                    p.accent
                } else {
                    p.border_strong
                }),
        );
    }
    let next = match step {
        Music if app.settings.library_folders.is_empty() => tr("Plus tard", "Maybe later"),
        Music => tr("Ouvrir ma bibliothèque", "Open my library"),
        _ => tr("Continuer", "Continue"),
    };
    div()
        .flex_1()
        .min_h_0()
        .flex()
        .items_center()
        .justify_center()
        .px(px(12.))
        .child(
            div()
                .w_full()
                .max_w(px(490.))
                .flex()
                .flex_col()
                .gap(px(if compact { 14. } else { 20. }))
                .rounded(px(22.))
                .border_1()
                .border_color(p.border)
                .bg(p.surface)
                .p(px(if compact { 18. } else { 32. }))
                // Full logo on the welcome step, the bird alone on the next ones.
                .child(if step == Welcome {
                    div()
                        .flex()
                        .flex_col()
                        .items_center()
                        .gap(px(if compact { 12. } else { 18. }))
                        .child(sonydy_logo(if compact { 114. } else { 152. }, p))
                        .child(progress)
                } else {
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(sonydy_bird(32., p))
                        .child(progress)
                })
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(6.))
                        .child(
                            div()
                                .font_weight(FontWeight::BOLD)
                                .text_size(px(if compact { 21. } else { 26. }))
                                .text_color(p.text_primary)
                                .child(title),
                        )
                        .child(
                            div()
                                .text_size(px(14.))
                                .text_color(p.text_secondary)
                                .child(body),
                        ),
                )
                .child(options)
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .when(step != Welcome, |d| {
                            d.child(
                                glass_button("welcome-back", None, tr("Retour", "Back"), p)
                                    .on_click(cx.listener(move |app, _, _, cx| {
                                        app.onboarding =
                                            if step == Music { Theme } else { Welcome };
                                        cx.notify();
                                    })),
                            )
                        })
                        .child(
                            primary_button("welcome-next", None, next, p)
                                .when(step == Welcome, |d| d.w_full())
                                .on_click(cx.listener(move |app, _, _, cx| {
                                    match step {
                                        Welcome => app.onboarding = Theme,
                                        Theme => app.onboarding = Music,
                                        Music => app.finish_onboarding(),
                                    }
                                    cx.notify();
                                })),
                        ),
                ),
        )
}
