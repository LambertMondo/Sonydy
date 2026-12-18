//! La fenêtre, le moteur et la barre système partagent la langue de la session.
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    #[default]
    Fr,
    En,
}

static ENGLISH: AtomicBool = AtomicBool::new(false);

pub fn set_language(language: Language) {
    ENGLISH.store(language == Language::En, Ordering::Relaxed);
}

pub fn english() -> bool {
    ENGLISH.load(Ordering::Relaxed)
}

pub fn tr(fr: &'static str, en: &'static str) -> &'static str {
    if english() {
        en
    } else {
        fr
    }
}

// Les deux messages sont validés par format! à la compilation, y compris les arguments nommés.
#[macro_export]
macro_rules! tf {
    ($fr:literal, $en:literal $(, $arg:expr)* $(,)?) => {
        if $crate::i18n::english() {
            format!($en $(, $arg)*)
        } else {
            format!($fr $(, $arg)*)
        }
    };
}

// Ces valeurs de repli sont déjà présentes dans les bibliothèques existantes.
// Ne jamais les réécrire dans les tags ni dans les clés de regroupement.
pub fn artist(value: &str) -> &str {
    if value == "Artiste inconnu" && english() {
        "Unknown artist"
    } else {
        value
    }
}

pub fn album(value: &str) -> &str {
    if value == "Album inconnu" && english() {
        "Unknown album"
    } else {
        value
    }
}

pub fn title(value: &str) -> &str {
    if value == "Titre inconnu" && english() {
        "Unknown title"
    } else {
        value
    }
}

pub fn tracks(n: usize) -> String {
    let unit = if n == 1 {
        tr("titre", "track")
    } else {
        tr("titres", "tracks")
    };
    format!("{n} {unit}")
}

pub fn albums(n: usize) -> String {
    if n == 1 {
        "1 album".to_owned()
    } else {
        format!("{n} albums")
    }
}

pub fn output(name: &str) -> &str {
    match name {
        "Sortie système par défaut" | "System default" => {
            tr("Sortie système par défaut", "System default")
        }
        "Aucune sortie audio disponible" | "No audio output available" => tr(
            "Aucune sortie audio disponible",
            "No audio output available",
        ),
        _ => name,
    }
}
