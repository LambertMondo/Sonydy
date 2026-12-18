//! Low-level process tuning: glibc allocator and targeted GPU/Vulkan selection.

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

/// Call first in `main()`, before any thread or GPU context:
/// 1. Caps glibc arenas (`M_ARENA_MAX=2`, 128 KB trim/mmap) to limit fragmentation.
/// 2. Enables compact 2D Vulkan settings in `blade-graphics`.
/// 3. On multi-GPU Wayland, points `VK_DRIVER_FILES` at the light iGPU ICD (ANV/RADV),
///    so `libvulkan` skips the 100+ MB NVIDIA driver.
pub fn configure_process_before_threads() {
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    unsafe {
        let _ = mallopt(M_ARENA_MAX, 2);
        let _ = mallopt(M_TRIM_THRESHOLD, 128 * 1024);
        let _ = mallopt(M_MMAP_THRESHOLD, 128 * 1024);
    }

    // SAFETY: called at the very start of `main()`, before any other thread exists.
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

/// Returns freed glibc heap pages to the kernel (after shader compilation,
/// library scans or image cache purges).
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

/// Detects a light iGPU (Intel 0x8086 or AMD 0x1002) with its own Vulkan ICD on Wayland,
/// to avoid `dlopen`ing every ICD (NVIDIA + LLVM/lavapipe).
/// Honors any explicit choice (`VK_DRIVER_FILES`, `VK_ICD_FILENAMES`, `ZED_DEVICE_ID`,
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
