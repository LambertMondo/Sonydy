//! "About" tab of Settings: what Sonydy is, its source code and its author.

use crate::i18n::tr;
use crate::theme::{Radii, ThemePalette};
use crate::ui::components::button::{glass_button, icon_svg, primary_button, sonydy_logo, tip};
use crate::ui::components::glass_panel::choice_group;
use gpui::{div, prelude::*, px, AnyElement, FontWeight};

/// Sonydy's source code, where a star helps the project.
pub const REPOSITORY_URL: &str = env!("CARGO_PKG_REPOSITORY");
/// The author's profiles.
pub const AUTHOR_GITHUB_URL: &str = "https://github.com/LambertMondo";
pub const AUTHOR_LINKEDIN_URL: &str = "https://www.linkedin.com/in/lambertmondo";

/// A URL without its scheme, as shown in tooltips.
fn short_url(url: &str) -> &str {
    url.trim_start_matches("https://").trim_start_matches("www.")
}

pub fn about_tab(compact: bool, palette: &ThemePalette) -> AnyElement {
    let pad = if compact { 18.0 } else { 28.0 };

    let star = primary_button(
        "about-star",
        Some("icons/star.svg"),
        tr("Mettre une étoile sur GitHub", "Star on GitHub"),
        palette,
    )
    .tooltip(tip(short_url(REPOSITORY_URL), palette))
    .on_click(|_, _, cx| cx.open_url(REPOSITORY_URL));

    let profile = |id: &'static str, icon: &'static str, label: &'static str, url: &'static str| {
        glass_button(id, Some(icon), label, palette)
            .tooltip(tip(short_url(url), palette))
            .on_click(move |_, _, cx| cx.open_url(url))
    };

    let app_card = choice_group(palette)
        .p(px(pad))
        .items_center()
        .gap(px(if compact { 12.0 } else { 16.0 }))
        .child(sonydy_logo(if compact { 114.0 } else { 152.0 }, palette))
        .child(
            div()
                .px(px(10.0))
                .py(px(3.0))
                .rounded(px(Radii::PILL))
                .bg(palette.surface_subtle)
                .border_1()
                .border_color(palette.border)
                .text_size(px(12.0))
                .text_color(palette.text_secondary)
                .child(format!(
                    "Version {} · {}",
                    env!("CARGO_PKG_VERSION"),
                    tr("Logiciel libre, AGPL-3.0", "Free software, AGPL-3.0"),
                )),
        )
        .child(
            div()
                .max_w(px(520.0))
                .text_center()
                .text_size(px(14.0))
                .line_height(px(21.0))
                .text_color(palette.text_secondary)
                .child(tr(
                    "Sonydy est un lecteur de musique natif pour Linux, écrit en Rust avec GPUI. \
                     Il lit les fichiers de cet appareil sans les déplacer et habille chaque \
                     morceau des couleurs de sa pochette.",
                    "Sonydy is a native music player for Linux, written in Rust with GPUI. \
                     It plays the files on this device without moving them and dresses each \
                     track in the colors of its cover.",
                )),
        )
        .child(star);

    let author_card = choice_group(palette)
        .px(px(pad))
        .py(px(16.0))
        .when(compact, |d| d.items_start().gap(px(12.0)))
        .when(!compact, |d| {
            d.flex_row().items_center().justify_between().gap(px(18.0))
        })
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(2.0))
                .child(
                    div()
                        .text_size(px(14.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(palette.text_primary)
                        .child(tr("Créé par Mondo", "Made by Mondo")),
                )
                .child(
                    div()
                        .text_size(px(12.4))
                        .text_color(palette.text_secondary)
                        .child(tr(
                            "Retrouvez-moi sur GitHub et LinkedIn",
                            "Find me on GitHub and LinkedIn",
                        )),
                ),
        )
        .child(
            div()
                .flex()
                .flex_wrap()
                .gap(px(8.0))
                .child(profile("about-github", "icons/github.svg", "GitHub", AUTHOR_GITHUB_URL))
                .child(profile(
                    "about-linkedin",
                    "icons/linkedin.svg",
                    "LinkedIn",
                    AUTHOR_LINKEDIN_URL,
                )),
        );

    let made_with_love = div()
        .flex()
        .items_center()
        .justify_center()
        .gap(px(7.0))
        .py(px(4.0))
        .text_size(px(12.8))
        .text_color(palette.text_secondary)
        .child(icon_svg("icons/heart-filled.svg", 14.0, palette.accent))
        .child(tr(
            "Fait avec amour pour l’écosystème Linux",
            "Made with love for the Linux ecosystem",
        ));

    div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(12.0))
        .child(app_card)
        .child(author_card)
        .child(made_with_love)
        .into_any_element()
}
