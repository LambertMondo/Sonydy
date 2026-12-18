use crate::models::{AppSettings, CURRENT_SETTINGS_SCHEMA};
use crate::storage::settings_path;
use anyhow::Result;

pub fn load_settings() -> AppSettings {
    let path = settings_path();
    match std::fs::read_to_string(&path) {
        Ok(raw) => {
            let mut settings: AppSettings = serde_json::from_str(&raw).unwrap_or_default();
            // Migration douce v1 -> v2 : les badges de format audio sont masqués par défaut
            // (l'utilisateur peut toujours les réactiver dans Paramètres).
            let raw_has_schema = raw.contains("settings_schema_version");
            if !raw_has_schema || settings.settings_schema_version < CURRENT_SETTINGS_SCHEMA {
                settings.show_format_badges = false;
                settings.settings_schema_version = CURRENT_SETTINGS_SCHEMA;
                let _ = save_settings(&settings);
            }
            settings
        }
        Err(err) if err.kind() == std::io::ErrorKind::NotFound && !super::db_path().exists() => {
            let settings = first_run_settings();
            if let Err(err) = save_settings(&settings) {
                log::warn!("Impossible de sauvegarder le premier démarrage : {err}");
            }
            settings
        }
        Err(_) => AppSettings::default(),
    }
}

pub fn save_settings(settings: &AppSettings) -> Result<()> {
    let path = settings_path();
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let json = serde_json::to_string_pretty(settings)?;
    std::fs::write(&path, json)?;
    Ok(())
}

fn first_run_settings() -> AppSettings {
    AppSettings {
        onboarding_complete: false,
        library_folders: Vec::new(),
        ..Default::default()
    }
}

#[test]
fn first_run_is_explicit_and_legacy_profiles_are_preserved() {
    let mut fresh = first_run_settings();
    assert!(!fresh.onboarding_complete && fresh.library_folders.is_empty());
    fresh.language = crate::i18n::Language::En;
    let resumed: AppSettings =
        serde_json::from_str(&serde_json::to_string(&fresh).unwrap()).unwrap();
    assert!(!resumed.onboarding_complete);
    assert_eq!(resumed.language, crate::i18n::Language::En);
    let legacy: AppSettings = serde_json::from_str(r#"{"library_folders":["/music"]}"#).unwrap();
    assert!(legacy.onboarding_complete);
    assert_eq!(legacy.language, crate::i18n::Language::Fr);
    assert_eq!(legacy.library_folders, [std::path::PathBuf::from("/music")]);
}
