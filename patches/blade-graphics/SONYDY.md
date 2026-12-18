# blade-graphics changes for Sonydy

Source of the blade-graphics 0.7.1 crate, licensed under MIT (see `LICENSE`). Local changes, all in `src/vulkan/`:

- `init.rs`: on Wayland, NVIDIA PRIME detection no longer forces the discrete GPU. Three opt-in environment variables, set by Sonydy before startup: `BLADE_DISABLE_RAY_TRACING` skips ray tracing, `BLADE_PREFER_IGPU` picks the integrated GPU first, and `BLADE_COMPACT_ALLOC` uses smaller allocation chunks (512 KB–4 MB) suited to a 2D UI.
- `resource.rs`: buffers, textures and acceleration structures are destroyed only after the queue is idle, so a window can close while frames are still in flight.
- `mod.rs` and `resource.rs`: a poisoned queue lock no longer panics.
- `Cargo.toml`: lint settings accepted by current Rust.
