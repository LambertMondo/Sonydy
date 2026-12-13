use std::path::Path;

pub const SUPPORTED_EXTENSIONS: &[&str] = &[
    // Pur Rust natif via Symphonia + symphonia-opus
    "flac", "mp3", "mp2", "mp1", "wav", "wave", "aiff", "aif", "aifc", "ogg", "oga", "opus",
    "m4a", "m4b", "mp4", "aac", "alac", "caf", "mkv", "mka", "webm",
    // Formats étendus pris en charge automatiquement via fallback FFmpeg
    "wma", "ape", "wv", "mpc", "dsf", "dff", "ac3", "amr", "spx", "au", "snd",
];

pub const SUPPORTED_FORMAT_BADGES: &[&str] = &[
    "FLAC",
    "MP3",
    "WAV",
    "OGG Vorbis",
    "OPUS",
    "AAC / M4A",
    "ALAC",
    "AIFF",
    "MKV / WebM",
    "CAF",
    "WMA / APE / DSD (FFmpeg)",
];

pub fn is_supported_audio_file(path: &Path) -> bool {
    let Some(ext) = path.extension().and_then(|e| e.to_str()) else {
        return false;
    };
    let lower = ext.to_ascii_lowercase();
    SUPPORTED_EXTENSIONS.contains(&lower.as_str())
}

pub fn format_label_for_path(path: &Path) -> String {
    let Some(ext) = path.extension().and_then(|e| e.to_str()) else {
        return "AUDIO".to_string();
    };
    match ext.to_ascii_lowercase().as_str() {
        "flac" => "FLAC",
        "mp3" => "MP3",
        "mp2" => "MP2",
        "mp1" => "MP1",
        "wav" | "wave" => "WAV",
        "aiff" | "aif" | "aifc" => "AIFF",
        "ogg" | "oga" => "OGG",
        "opus" => "OPUS",
        "m4a" | "m4b" | "mp4" => "M4A",
        "aac" => "AAC",
        "alac" => "ALAC",
        "caf" => "CAF",
        "mkv" | "mka" => "MKV",
        "webm" => "WebM",
        "wma" => "WMA",
        "ape" => "APE",
        "wv" => "WavPack",
        "mpc" => "MPC",
        "dsf" | "dff" => "DSD",
        "ac3" => "AC3",
        other => return other.to_ascii_uppercase(),
    }
    .to_string()
}
