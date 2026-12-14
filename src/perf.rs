//! Optimisations bas-niveau processus, allocateur glibc et sélection chirurgicale GPU/Vulkan.

use std::path::Path;

#[cfg(all(target_os = "linux", target_env = "gnu"))]
unsafe extern "C" {
    fn mallopt(param: i32, value: i32) -> i32;
    fn malloc_trim(pad: usize) -> i32;
}

#[cfg(all(target_os = "linux", target_env = "gnu"))]
const M_TRIM_THRESHOLD: i32 = -1;
#[cfg(all(target_os = "linux", target_env = "gnu"))]
const M_MMAP_THRESHOLD: i32 = -3;
#[cfg(all(target_os = "linux", target_env = "gnu"))]
const M_ARENA_MAX: i32 = -8;

/// À appeler tout au début de `main()`, AVANT de créer le moindre thread ou contexte GPU :
/// 1. Configure les arènes glibc (`M_ARENA_MAX=2`, seuils `trim`/`mmap` 128 Ko) pour supprimer
///    la fragmentation multi-arènes sur les threads audio/GPUI/PipeWire.
/// 2. Active les optimisations Vulkan 2D compactes dans `blade-graphics` (zéro Ray Tracing,
///    tranches GPU 512 Ko–4 Mo, MSAA intermédiaire désactivé).
/// 3. Sur Wayland multi-GPU, pré-filtre `VK_DRIVER_FILES` sur l'ICD léger de l'iGPU détecté
///    (Intel ANV sans LLVM / AMD RADV), empêchant `libvulkan` de charger en mémoire les 100+ Mo
///    du driver propriétaire NVIDIA + Ray Tracing pour un simple lecteur audio 2D.
pub fn configure_process_before_threads() {
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    unsafe {
        let _ = mallopt(M_ARENA_MAX, 2);
        let _ = mallopt(M_TRIM_THRESHOLD, 128 * 1024);
        let _ = mallopt(M_MMAP_THRESHOLD, 128 * 1024);
    }

    // SAFETY: appelé au tout début de `main()` avant la création de tout thread secondaire.
    unsafe {
        set_default_env("BLADE_DISABLE_RAY_TRACING", "1");
        set_default_env("BLADE_PREFER_IGPU", "1");
        set_default_env("BLADE_COMPACT_ALLOC", "1");
        set_default_env("ZED_PATH_SAMPLE_COUNT", "1");

        if let Some(icd_path) = select_lightweight_wayland_vulkan_icd() {
            set_default_env("VK_DRIVER_FILES", &icd_path);
        }
    }
}

/// Restitue immédiatement au noyau Linux les pages de tas glibc libérées (après compilation
/// de shaders Naga, scan de bibliothèque ou purge de cache d'images).
pub fn reclaim_unused_heap() {
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    unsafe {
        let _ = malloc_trim(0);
    }
}

unsafe fn set_default_env(key: &str, val: &str) {
    if std::env::var_os(key).is_none() {
        unsafe {
            std::env::set_var(key, val);
        }
    }
}

/// Détecte si un iGPU léger (Intel 0x8086 ou AMD 0x1002) dispose d'un ICD Vulkan dédié sur
/// Wayland, afin d'éviter le `dlopen` simultané de 10 ICDs (NVIDIA + LLVM/lavapipe).
/// Respecte tout choix explicite (`VK_DRIVER_FILES`, `VK_ICD_FILENAMES`, `ZED_DEVICE_ID`,
/// `SONYDY_GPU=discrete|nvidia`).
pub fn select_lightweight_wayland_vulkan_icd() -> Option<String> {
    if std::env::var_os("WAYLAND_DISPLAY").is_none() {
        return None;
    }
    if std::env::var_os("VK_DRIVER_FILES").is_some()
        || std::env::var_os("VK_ICD_FILENAMES").is_some()
        || std::env::var_os("ZED_DEVICE_ID").is_some()
    {
        return None;
    }
    if let Ok(pref) = std::env::var("SONYDY_GPU") {
        let p = pref.to_ascii_lowercase();
        if p == "discrete" || p == "nvidia" || p == "auto" {
            return None;
        }
    }

    let mut has_intel = false;
    let mut has_amd = false;

    if let Ok(entries) = std::fs::read_dir("/sys/class/drm") {
        for entry in entries.flatten() {
            let name = entry.file_name();
            let Some(name_str) = name.to_str() else {
                continue;
            };
            if !name_str.starts_with("renderD") {
                continue;
            }
            let vendor_path = entry.path().join("device/vendor");
            if let Ok(vendor) = std::fs::read_to_string(vendor_path) {
                match vendor.trim() {
                    "0x8086" => has_intel = true,
                    "0x1002" => has_amd = true,
                    _ => {}
                }
            }
        }
    }

    if has_intel {
        for candidate in [
            "/usr/share/vulkan/icd.d/intel_icd.json",
            "/usr/share/vulkan/icd.d/intel_icd.x86_64.json",
            "/usr/share/vulkan/icd.d/intel_hasvk_icd.json",
            "/usr/share/vulkan/icd.d/intel_hasvk_icd.x86_64.json",
        ] {
            if Path::new(candidate).is_file() {
                return Some(candidate.to_string());
            }
        }
    }

    if has_amd {
        for candidate in [
            "/usr/share/vulkan/icd.d/radeon_icd.json",
            "/usr/share/vulkan/icd.d/radeon_icd.x86_64.json",
        ] {
            if Path::new(candidate).is_file() {
                return Some(candidate.to_string());
            }
        }
    }

    None
}
