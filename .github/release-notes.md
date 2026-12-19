Sonydy is a native music player for Linux, written in Rust with GPUI.

## Install

```sh
curl -fsSL https://raw.githubusercontent.com/LambertMondo/Sonydy/main/install.sh | sh
```

The same command updates Sonydy. To install by hand, download the archive for your machine below, put `sonydy` in `~/.local/bin`, then run `sonydy --install-desktop` to add it to your applications menu. Each archive has a `.sha256` checksum.

Sonydy runs on Debian 12, Ubuntu 24.04, Fedora 37 and newer distributions. It needs PipeWire and a Vulkan graphics driver. FFmpeg is optional: it adds rare formats and the waveform. The x86_64 build is tested; the ARM64 build is new, so please report any problem in the issues.
