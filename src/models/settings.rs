use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum ThemeId {
    #[default]
    Graphite,
    Argent,
    Minuit,
    CreamyWhite,
    DeepBlack,
    CreamyDarcula,
}

impl ThemeId {
    pub const OSMOSE: [Self; 3] = [Self::Graphite, Self::Argent, Self::Minuit];
    pub const ALL: [ThemeId; 6] = [
        Self::Graphite,
        Self::Argent,
        Self::Minuit,
        ThemeId::CreamyWhite,
        ThemeId::DeepBlack,
        ThemeId::CreamyDarcula,
    ];

    pub fn display_name(self) -> &'static str {
        match self {
            Self::Graphite => "Graphite",
            Self::Argent => "Argent",
            Self::Minuit => "Minuit",
            ThemeId::CreamyWhite => "Glassy Blanc Crème",
            ThemeId::DeepBlack => "Noir Profond",
            ThemeId::CreamyDarcula => "Darcula Crémeux",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Self::Graphite => "Anthracite et orange incandescent",
            Self::Argent => "Gris minéral et bleu électrique",
            Self::Minuit => "Bleu profond et violet lumineux",
            ThemeId::CreamyWhite => "Porcelaine chaude & verre lumineux",
            ThemeId::DeepBlack => "Obsidienne OLED & verre fumé",
            ThemeId::CreamyDarcula => "Ardoise veloutée & parchemin doux",
        }
    }

    pub fn is_dark(self) -> bool {
        !matches!(self, ThemeId::CreamyWhite | Self::Argent)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum AccentPreset {
    #[default]
    ThemeDefault,
    Caramel,
    Champagne,
    Sauge,
    Ardoise,
    Prune,
}

impl AccentPreset {
    pub const ALL: [AccentPreset; 6] = [
        AccentPreset::ThemeDefault,
        AccentPreset::Caramel,
        AccentPreset::Champagne,
        AccentPreset::Sauge,
        AccentPreset::Ardoise,
        AccentPreset::Prune,
    ];

    pub fn label(self) -> &'static str {
        match self {
            AccentPreset::ThemeDefault => "Natif du thème",
            AccentPreset::Caramel => "Caramel",
            AccentPreset::Champagne => "Champagne",
            AccentPreset::Sauge => "Sauge",
            AccentPreset::Ardoise => "Ardoise",
            AccentPreset::Prune => "Prune",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum ListDensity {
    #[default]
    Airy,
    Compact,
}

impl ListDensity {
    pub fn label(self) -> &'static str {
        match self {
            ListDensity::Airy => "Aérée",
            ListDensity::Compact => "Compacte",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum FontScale {
    #[default]
    Normal,
    Large,
}

impl FontScale {
    pub fn label(self) -> &'static str {
        match self {
            FontScale::Normal => "Normale (100%)",
            FontScale::Large => "Confort (108%)",
        }
    }

    pub fn factor(self) -> f32 {
        match self {
            FontScale::Normal => 1.0,
            FontScale::Large => 1.08,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum RepeatMode {
    #[default]
    Off,
    All,
    One,
}

impl RepeatMode {
    pub fn cycle(self) -> Self {
        match self {
            RepeatMode::Off => RepeatMode::All,
            RepeatMode::All => RepeatMode::One,
            RepeatMode::One => RepeatMode::Off,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            RepeatMode::Off => "Répétition désactivée",
            RepeatMode::All => "Répéter la liste",
            RepeatMode::One => "Répéter ce morceau",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum AllTracksSort {
    #[default]
    AlphaAsc,
    AlphaDesc,
    PlaysDesc,
    PlaysAsc,
    DurationDesc,
    DurationAsc,
}

impl AllTracksSort {
    pub fn is_alpha(self) -> bool {
        matches!(self, AllTracksSort::AlphaAsc | AllTracksSort::AlphaDesc)
    }

    pub fn is_plays(self) -> bool {
        matches!(self, AllTracksSort::PlaysDesc | AllTracksSort::PlaysAsc)
    }

    pub fn is_duration(self) -> bool {
        matches!(
            self,
            AllTracksSort::DurationDesc | AllTracksSort::DurationAsc
        )
    }

    pub fn next_alpha(self) -> Self {
        if self == AllTracksSort::AlphaAsc {
            AllTracksSort::AlphaDesc
        } else {
            AllTracksSort::AlphaAsc
        }
    }

    pub fn next_plays(self) -> Self {
        if self == AllTracksSort::PlaysDesc {
            AllTracksSort::PlaysAsc
        } else {
            AllTracksSort::PlaysDesc
        }
    }

    pub fn next_duration(self) -> Self {
        if self == AllTracksSort::DurationDesc {
            AllTracksSort::DurationAsc
        } else {
            AllTracksSort::DurationDesc
        }
    }

    pub fn name_col_label(self) -> &'static str {
        match self {
            AllTracksSort::AlphaAsc => "Nom ↑",
            AllTracksSort::AlphaDesc => "Nom ↓",
            _ => "Nom",
        }
    }

    pub fn plays_col_label(self) -> &'static str {
        match self {
            AllTracksSort::PlaysDesc => "Lecture ↓",
            AllTracksSort::PlaysAsc => "Lecture ↑",
            _ => "Lecture",
        }
    }

    pub fn duration_col_label(self) -> &'static str {
        match self {
            AllTracksSort::DurationDesc => "Durée ↓",
            AllTracksSort::DurationAsc => "Durée ↑",
            _ => "Durée",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum CloseBehavior {
    /// Demande à l'utilisateur à chaque fermeture (avec option de mémorisation)
    #[default]
    Ask,
    /// Maintient Sonydy actif en arrière-plan dans la barre système
    KeepInBackground,
    /// Quitte complètement l'application
    Quit,
}

impl CloseBehavior {
    pub const ALL: [CloseBehavior; 3] = [
        CloseBehavior::Ask,
        CloseBehavior::KeepInBackground,
        CloseBehavior::Quit,
    ];

    pub fn label(self) -> &'static str {
        match self {
            CloseBehavior::Ask => "Toujours demander",
            CloseBehavior::KeepInBackground => "Arrière-plan",
            CloseBehavior::Quit => "Quitter",
        }
    }
}

pub const CURRENT_SETTINGS_SCHEMA: u32 = 2;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AppSettings {
    pub settings_schema_version: u32,
    pub theme: ThemeId,
    pub accent: AccentPreset,
    pub glass_opacity: u8,
    pub ambient_glow: bool,
    pub beat_pulse: bool,
    pub window_transparency: bool,
    pub density: ListDensity,
    pub font_scale: FontScale,
    pub show_play_counts: bool,
    pub show_format_badges: bool,
    pub all_tracks_sort: AllTracksSort,
    pub close_behavior: CloseBehavior,
    pub queue_panel_width: Option<f32>,
    pub high_precision_resampling: bool,
    pub output_device: Option<String>,
    pub library_folders: Vec<PathBuf>,
    pub watch_folders: bool,
    pub volume: f32,
    pub shuffle: bool,
    pub repeat: RepeatMode,
}

impl Default for AppSettings {
    fn default() -> Self {
        let mut folders = Vec::new();
        if let Some(music_dir) = dirs::audio_dir()
            && music_dir.exists()
        {
            folders.push(music_dir);
        }
        Self {
            settings_schema_version: CURRENT_SETTINGS_SCHEMA,
            theme: ThemeId::Graphite,
            accent: AccentPreset::ThemeDefault,
            glass_opacity: 76,
            ambient_glow: true,
            beat_pulse: true,
            window_transparency: true,
            density: ListDensity::Airy,
            font_scale: FontScale::Normal,
            show_play_counts: true,
            show_format_badges: false,
            all_tracks_sort: AllTracksSort::AlphaAsc,
            close_behavior: CloseBehavior::Ask,
            queue_panel_width: None,
            high_precision_resampling: true,
            output_device: None,
            library_folders: folders,
            watch_folders: true,
            volume: 0.78,
            shuffle: false,
            repeat: RepeatMode::Off,
        }
    }
}
