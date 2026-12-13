use crate::storage::artwork_cache_dir;
use image::imageops::FilterType;
use image::{DynamicImage, GenericImageView};
use std::path::{Path, PathBuf};

pub struct ProcessedArtwork {
    pub cached_path: PathBuf,
    pub ambient_primary: [u8; 3],
    pub ambient_secondary: [u8; 3],
}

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

fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf29ce484222325;
    for &b in bytes {
        hash ^= b as u64;
        hash = hash.wrapping_mul(0x100000001b3);
    }
    hash
}

fn blur_sibling_path(artwork_path: &Path) -> PathBuf {
    let stem = artwork_path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("cover");
    let parent = artwork_path
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_else(artwork_cache_dir);
    parent.join(format!("{stem}_blur.png"))
}

fn generate_blurred_from_image(img: &DynamicImage, dest: &Path) {
    if dest.exists() {
        return;
    }
    let small = img.resize_exact(96, 96, FilterType::Triangle);
    let blurred = image::imageops::blur(&small, 12.0);
    let smooth = DynamicImage::ImageRgba8(blurred).resize_exact(280, 280, FilterType::CatmullRom);
    let _ = smooth.save(dest);
}

/// Retourne le chemin d'une version floutée (flou gaussien réel) de la pochette.
/// La génère automatiquement en cache si elle n'existe pas encore.
pub fn ensure_blurred_artwork(artwork_path: &Path) -> Option<PathBuf> {
    if !artwork_path.exists() {
        return None;
    }
    let dest = blur_sibling_path(artwork_path);
    if dest.exists() {
        return Some(dest);
    }
    let img = image::open(artwork_path).ok()?;
    generate_blurred_from_image(&img, &dest);
    dest.exists().then_some(dest)
}

/// Sauvegarde la pochette redimensionnée en cache, génère sa variante floutée
/// et extrait deux teintes ambiantes harmonieuses.
pub fn cache_artwork_bytes(raw_bytes: &[u8]) -> Option<ProcessedArtwork> {
    if raw_bytes.is_empty() {
        return None;
    }

    let hash = fnv1a_64(raw_bytes);
    let cache_dir = artwork_cache_dir();
    let cached_path = cache_dir.join(format!("{hash:016x}.png"));
    let blur_path = blur_sibling_path(&cached_path);

    let img = if cached_path.exists() {
        image::open(&cached_path).ok()?
    } else {
        let decoded = image::load_from_memory(raw_bytes).ok()?;
        let resized = if decoded.width() > 512 || decoded.height() > 512 {
            decoded.resize(512, 512, FilterType::Triangle)
        } else {
            decoded
        };
        let _ = resized.save(&cached_path);
        resized
    };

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
