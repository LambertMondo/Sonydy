use crate::storage::artwork_cache_dir;
use image::imageops::FilterType;
use image::{DynamicImage, GenericImageView};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

pub struct ProcessedArtwork {
    pub cached_path: PathBuf,
    pub ambient_primary: [u8; 3],
    pub ambient_secondary: [u8; 3],
}

const FULL_SQUARE_SIZE: u32 = 400;
const THUMB_SQUARE_SIZE: u32 = 144;
const BLUR_SIZE: u32 = 144;

const FOLDER_COVER_CANDIDATES: &[&str] = &[
    "cover.jpg",
    "cover.jpeg",
    "cover.png",
    "cover.webp",
    "folder.jpg",
    "folder.jpeg",
    "folder.png",
    "front.jpg",
    "front.png",
    "album.jpg",
    "album.png",
    "artwork.jpg",
    "artwork.png",
    "Cover.jpg",
    "Cover.png",
    "Folder.jpg",
];

fn resolved_cache() -> &'static Mutex<HashMap<(PathBuf, u8), PathBuf>> {
    static CACHE: OnceLock<Mutex<HashMap<(PathBuf, u8), PathBuf>>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf29ce484222325;
    for &b in bytes {
        hash ^= b as u64;
        hash = hash.wrapping_mul(0x100000001b3);
    }
    hash
}

fn base_stem(artwork_path: &Path) -> String {
    let stem = artwork_path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("cover");
    stem.strip_suffix("_sq")
        .or_else(|| stem.strip_suffix("_th"))
        .or_else(|| stem.strip_suffix("_blur2"))
        .or_else(|| stem.strip_suffix("_blur"))
        .unwrap_or(stem)
        .to_string()
}

fn sibling_path(artwork_path: &Path, suffix: &str) -> PathBuf {
    let stem = base_stem(artwork_path);
    let parent = artwork_path
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_else(artwork_cache_dir);
    parent.join(format!("{stem}{suffix}"))
}

fn save_rgb_jpeg(img: &DynamicImage, dest: &Path) {
    if dest.exists() {
        return;
    }
    let rgb = img.to_rgb8();
    let _ = rgb.save(dest);
}

fn generate_square_variant(img: &DynamicImage, size: u32, dest: &Path) {
    if dest.exists() {
        return;
    }
    let cropped = img.resize_to_fill(size, size, FilterType::Triangle);
    save_rgb_jpeg(&cropped, dest);
}

/// Génère un véritable flou atmosphérique velouté façon Gapless :
/// 1. Réduction douce 56×56 + léger rehaussement de saturation (évite le gris terne)
/// 2. Double passe gaussienne large (σ = 10.5 puis σ = 7.5 → équivalent σ ≈ 135 px plein écran)
/// 3. Rééchantillonnage Catmull-Rom 144×144 + vignettage radial subtil sur les bords.
fn generate_blurred_from_image(img: &DynamicImage, dest: &Path) {
    if dest.exists() {
        return;
    }
    let mut small = img.resize_to_fill(56, 56, FilterType::Triangle).to_rgba8();
    // Rehaussement chromatique subtil (+36 % saturation) pour un halo riche façon Gapless
    for p in small.pixels_mut() {
        let r = p[0] as f32;
        let g = p[1] as f32;
        let b = p[2] as f32;
        let luma = 0.299 * r + 0.587 * g + 0.114 * b;
        let sat = 1.36;
        p[0] = (luma + (r - luma) * sat).clamp(0.0, 255.0) as u8;
        p[1] = (luma + (g - luma) * sat).clamp(0.0, 255.0) as u8;
        p[2] = (luma + (b - luma) * sat).clamp(0.0, 255.0) as u8;
    }

    let pass1 = image::imageops::blur(&small, 10.5);
    let pass2 = image::imageops::blur(&pass1, 7.5);
    let mut smooth = DynamicImage::ImageRgba8(pass2)
        .resize_exact(BLUR_SIZE, BLUR_SIZE, FilterType::CatmullRom)
        .to_rgb8();

    // Vignettage radial doux (centre lumineux, périphérie veloutée)
    let half = (BLUR_SIZE as f32) * 0.5;
    let max_d = (half * half * 2.0).sqrt();
    for (x, y, p) in smooth.enumerate_pixels_mut() {
        let dx = x as f32 - half;
        let dy = y as f32 - half;
        let norm = ((dx * dx + dy * dy).sqrt() / max_d).clamp(0.0, 1.0);
        let vig = 1.0 - 0.18 * norm * norm;
        p[0] = ((p[0] as f32) * vig).clamp(0.0, 255.0) as u8;
        p[1] = ((p[1] as f32) * vig).clamp(0.0, 255.0) as u8;
        p[2] = ((p[2] as f32) * vig).clamp(0.0, 255.0) as u8;
    }

    let _ = smooth.save(dest);
}

/// Résout une variante carrée 1:1 optimisée pour l'affichage GPUI :
/// - `large = false` : miniature 144×144 (`_th.jpg`, ~82 Ko RGBA → 12× moins de RAM/VRAM)
/// - `large = true`  : pochette 400×400 (`_sq.jpg`, recadrée 1:1 pour coins arrondis GPU parfaits)
///
/// Migre paresseusement toute ancienne pochette `.png` non carrée dès le premier accès,
/// puis mémorise le chemin en RAM pour 0 appel système sur les frames suivantes.
pub fn resolve_display_artwork(artwork_path: &Path, large: bool) -> Option<PathBuf> {
    let key = (artwork_path.to_path_buf(), u8::from(large));
    if let Ok(map) = resolved_cache().lock()
        && let Some(cached) = map.get(&key)
    {
        return Some(cached.clone());
    }

    let (suffix, size) = if large {
        ("_sq.jpg", FULL_SQUARE_SIZE)
    } else {
        ("_th.jpg", THUMB_SQUARE_SIZE)
    };
    let dest = sibling_path(artwork_path, suffix);

    if !dest.exists() {
        let source = if artwork_path.exists() {
            artwork_path.to_path_buf()
        } else {
            let fallback_sq = sibling_path(artwork_path, "_sq.jpg");
            if fallback_sq.exists() {
                fallback_sq
            } else {
                return None;
            }
        };
        if let Ok(img) = image::open(&source) {
            generate_square_variant(&img, size, &dest);
        }
    }

    let final_path = if dest.exists() {
        dest
    } else if artwork_path.exists() {
        artwork_path.to_path_buf()
    } else {
        return None;
    };

    if let Ok(mut map) = resolved_cache().lock() {
        map.insert(key, final_path.clone());
    }
    Some(final_path)
}

/// Retourne le chemin d'une version floutée légère (`144×144` JPEG, flou gaussien réel).
pub fn ensure_blurred_artwork(artwork_path: &Path) -> Option<PathBuf> {
    let key = (artwork_path.to_path_buf(), 2u8);
    if let Ok(map) = resolved_cache().lock()
        && let Some(cached) = map.get(&key)
    {
        return Some(cached.clone());
    }

    let dest = sibling_path(artwork_path, "_blur2.jpg");
    if !dest.exists() {
        if !artwork_path.exists() {
            return None;
        }
        let img = image::open(artwork_path).ok()?;
        generate_blurred_from_image(&img, &dest);
    }

    if dest.exists() {
        if let Ok(mut map) = resolved_cache().lock() {
            map.insert(key, dest.clone());
        }
        Some(dest)
    } else {
        None
    }
}

/// Sauvegarde la pochette recadrée 1:1 en cache (`_sq.jpg` + `_th.jpg` + `_blur.jpg`)
/// et extrait deux teintes ambiantes harmonieuses.
pub fn cache_artwork_bytes(raw_bytes: &[u8]) -> Option<ProcessedArtwork> {
    if raw_bytes.is_empty() {
        return None;
    }

    let hash = fnv1a_64(raw_bytes);
    let cache_dir = artwork_cache_dir();
    let cached_path = cache_dir.join(format!("{hash:016x}_sq.jpg"));
    let thumb_path = cache_dir.join(format!("{hash:016x}_th.jpg"));
    let blur_path = cache_dir.join(format!("{hash:016x}_blur2.jpg"));

    let img = if cached_path.exists() {
        image::open(&cached_path).ok()?
    } else {
        let decoded = image::load_from_memory(raw_bytes).ok()?;
        let sq = decoded.resize_to_fill(FULL_SQUARE_SIZE, FULL_SQUARE_SIZE, FilterType::Triangle);
        save_rgb_jpeg(&sq, &cached_path);
        sq
    };

    generate_square_variant(&img, THUMB_SQUARE_SIZE, &thumb_path);
    generate_blurred_from_image(&img, &blur_path);
    let (ambient_primary, ambient_secondary) = extract_ambient_colors(&img);

    Some(ProcessedArtwork {
        cached_path,
        ambient_primary,
        ambient_secondary,
    })
}

/// Cherche une pochette locale dans le même dossier que le fichier audio (`cover.jpg`, `folder.png`...).
pub fn find_folder_artwork(track_path: &Path) -> Option<ProcessedArtwork> {
    let parent = track_path.parent()?;
    for candidate in FOLDER_COVER_CANDIDATES {
        let p = parent.join(candidate);
        if p.is_file()
            && let Ok(bytes) = std::fs::read(&p)
            && let Some(processed) = cache_artwork_bytes(&bytes)
        {
            return Some(processed);
        }
    }
    None
}

fn extract_ambient_colors(img: &DynamicImage) -> ([u8; 3], [u8; 3]) {
    let small = img.resize_exact(24, 24, FilterType::Triangle);
    let (w, h) = small.dimensions();

    let mut top_r = 0f64;
    let mut top_g = 0f64;
    let mut top_b = 0f64;
    let mut top_w = 0f64;

    let mut bot_r = 0f64;
    let mut bot_g = 0f64;
    let mut bot_b = 0f64;
    let mut bot_w = 0f64;

    for y in 0..h {
        for x in 0..w {
            let p = small.get_pixel(x, y);
            let r = p[0] as f64;
            let g = p[1] as f64;
            let b = p[2] as f64;
            let max_c = r.max(g).max(b);
            let min_c = r.min(g).min(b);
            let sat = if max_c > 0.0 {
                (max_c - min_c) / max_c
            } else {
                0.0
            };
            let luma = (0.299 * r + 0.587 * g + 0.114 * b) / 255.0;
            let luma_weight = if (0.12..=0.88).contains(&luma) {
                1.0
            } else {
                0.25
            };
            let weight = (0.25 + sat * 2.2) * luma_weight;

            if y < h / 2 {
                top_r += r * weight;
                top_g += g * weight;
                top_b += b * weight;
                top_w += weight;
            } else {
                bot_r += r * weight;
                bot_g += g * weight;
                bot_b += b * weight;
                bot_w += weight;
            }
        }
    }

    let c1 = if top_w > 0.0 {
        [
            (top_r / top_w).clamp(0.0, 255.0) as u8,
            (top_g / top_w).clamp(0.0, 255.0) as u8,
            (top_b / top_w).clamp(0.0, 255.0) as u8,
        ]
    } else {
        [184, 107, 67]
    };

    let c2 = if bot_w > 0.0 {
        [
            (bot_r / bot_w).clamp(0.0, 255.0) as u8,
            (bot_g / bot_w).clamp(0.0, 255.0) as u8,
            (bot_b / bot_w).clamp(0.0, 255.0) as u8,
        ]
    } else {
        [120, 96, 82]
    };

    (c1, c2)
}
