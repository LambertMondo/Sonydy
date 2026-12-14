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
