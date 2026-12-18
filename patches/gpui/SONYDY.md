# GPUI changes for Sonydy

Source of the gpui 0.2.2 crate, licensed under Apache-2.0 (see `LICENSE-APACHE`). The local manifest leaves out the upstream examples and tests. Every local change is marked with a `Sonydy` comment in the six files involved.

- The Wayland and X11 clients keep the event loop running without a window. Sonydy calls `cx.quit()` explicitly when the session ends. Recreating `Application` after each hide left old threads and graphics resources in the process.
- The Linux dispatcher starts at most four workers. The audio engine and the library scan use their own threads.
- The Blade atlas starts with 512 × 512 pages. A larger tile gets a page of its own size, without resizing its content.
- In `scene.rs` and `window.rs`, the equalizer bars change height when the scene is presented. Layout, mask and layer order stay cached.
- `Window::with_element_opacity` is public. The lyrics fade each verse near the edges of their panel at paint time, once scrolling has placed it.

After a GPUI update, build with `cargo build --release`, then run `python3 scripts/test-background.py` from the repository root, in a Linux graphical session with an audio output. The test starts an isolated player and plays a silent WAV.
