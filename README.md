<div align="center">

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/brand/sonydy-lilas.svg">
  <img src="assets/brand/sonydy-bleu-nuit.svg" alt="Sonydy" width="112">
</picture>

<h1>Sonydy</h1>

<p>A native music player for Linux.<br>Written in Rust, light on memory, designed with care and yours to customize.</p>

<a href="https://github.com/LambertMondo/Sonydy/releases"><img src="https://img.shields.io/github/v/release/LambertMondo/Sonydy?display_name=tag&color=801557" alt="Latest release"></a>
<a href="https://github.com/LambertMondo/Sonydy/actions/workflows/ci.yml"><img src="https://github.com/LambertMondo/Sonydy/actions/workflows/ci.yml/badge.svg" alt="Build status"></a>
<a href="LICENSE"><img src="https://img.shields.io/badge/license-AGPL--3.0-801557" alt="License: AGPL-3.0"></a>
<img src="https://img.shields.io/badge/platform-Linux-171e40" alt="Platform: Linux">
<img src="https://img.shields.io/badge/Rust-GPUI-ce92b8?logo=rust&logoColor=white" alt="Built with Rust and GPUI">
<a href="README.fr.md"><img src="https://img.shields.io/badge/lire_en-français-555" alt="Lire en français"></a>

</div>

<p align="center"><img src="assets/readme/teaser.webp" alt="Sonydy in ten seconds: the library, the bass halo, synced lyrics, six themes and every window size"></p>

<p align="center"><a href="#sonydy-in-one-minute">▶ Watch the full video (1 min)</a></p>

## Why Sonydy

Most music players on Linux were designed more than a decade ago. Sonydy is a fresh start: a native player written in Rust and drawn on the GPU with GPUI, the toolkit behind the Zed editor.

- **Native and light.** One binary, no browser engine inside. About 65 MB of RAM while playing.
- **Designed with care.** Covers come first, controls stay quiet, and every view keeps its rhythm from widescreen to mini.
- **Yours.** Six themes, six accent colors and a layout that follows your window, in English or French.

Memory in use with the window open and nothing playing:

| Player | Memory |
| --- | ---: |
| Sonydy | 45 MB |
| Gapless | 170 MB |

## Install

```sh
curl -fsSL https://raw.githubusercontent.com/LambertMondo/Sonydy/main/install.sh | sh
```

This downloads the latest release, checks its SHA-256 checksum, installs `sonydy` in `~/.local/bin` and adds Sonydy to your applications menu. You need neither root access nor Rust. Run the same command to update.

```sh
# Also make Sonydy your default audio player
curl -fsSL https://raw.githubusercontent.com/LambertMondo/Sonydy/main/install.sh | sh -s -- --default-audio
# Uninstall (your library and settings stay)
curl -fsSL https://raw.githubusercontent.com/LambertMondo/Sonydy/main/install.sh | sh -s -- --uninstall
```

To install by hand, download the archive for your machine from [Releases](https://github.com/LambertMondo/Sonydy/releases), put `sonydy` in `~/.local/bin`, then run `sonydy --install-desktop`.

Sonydy runs on Debian 12, Ubuntu 24.04, Fedora 37 and newer distributions, on x86_64 and ARM64. It needs PipeWire and a Vulkan graphics driver. It plays MP3, FLAC, ALAC, AAC, Ogg Vorbis, Opus, WAV and AIFF on its own. With FFmpeg installed, it also plays WMA, APE, Musepack, WavPack and DSD, and draws the waveform.

<details>
<summary><strong>Build from source</strong></summary>

Install Rust with [rustup](https://rustup.rs), then the system libraries. On Debian or Ubuntu:

```sh
sudo apt install build-essential pkg-config clang libclang-dev libasound2-dev libpipewire-0.3-dev \
  libwayland-dev libxkbcommon-dev libxkbcommon-x11-dev libxcb-render0-dev libxcb-shape0-dev \
  libxcb-xfixes0-dev libfontconfig-dev libfreetype-dev
```

Then build and install:

```sh
git clone https://github.com/LambertMondo/Sonydy.git
cd Sonydy
./install.sh --source
```

Sonydy builds GPUI and blade-graphics from the patched copies in `patches/`. Cargo picks them up automatically.

</details>

## A quick tour

### Your library, at a glance

<p align="center"><img src="assets/readme/library.webp" alt="The Sonydy library: the playing track on the left, the track list on the right"></p>

Point Sonydy at your music folders: it builds your library and keeps it in sync as files come and go. Covers, play counts and favorites sit side by side, and `Ctrl+K` finds a track, an artist or an album as you type. You can also open audio files from your file manager: Sonydy plays them right away, in its open window if it is running, without adding them to your library.

### Now playing

<p align="center"><img src="assets/readme/now-playing.webp" alt="The open player: the cover glows with the bass above the waveform and the controls" width="480"></p>

Open the player and the cover fills the window. Its colors spread across the background, and the light around it pulses with the bass. Click or drag the waveform to move anywhere in the track.

### Lyrics that follow the song

<p align="center"><img src="assets/readme/lyrics.webp" alt="Synced lyrics scrolling next to the cover"></p>

Sonydy reads the `.lrc` file next to a track, or the lyrics embedded in it. Synced lines scroll with the music and light up as they are sung. Click a line to jump to that moment.

### Albums, favorites and playlists

<p align="center"><img src="assets/readme/albums.webp" alt="A wall of album covers"></p>

Browse your albums as a wall of covers. Hover one and its record slides out; click it to open the album. Your favorites, your most played tracks and your playlists are one click away.

### Edit your tags

<p align="center"><img src="assets/readme/edit.webp" alt="The Edit track sheet with title, artist, album, genre, year and cover" width="460"></p>

Right-click a track to fix its title, artist, album, genre, year, track numbers or cover. Sonydy checks your changes on a temporary copy before writing them to the file.

### Make it yours

<p align="center"><img src="assets/readme/themes.webp" alt="Sonydy switching from Graphite to Silver, Midnight and back while the music plays"></p>

Switch between Graphite, Silver and Midnight from the title bar while the music plays. Settings hold all six themes, six accent colors, card opacity and the blur behind the cover.

### Any size

<p align="center"><img src="assets/readme/sizes.webp" alt="Sonydy in a wide window, a narrow window and the mini player"></p>

Sonydy reshapes itself as you resize it: the playing track and the queue beside your library in a wide window, a sidebar or a slim rail in a medium one, tabs at the bottom in a narrow one. The Mini button turns it into a compact player.

## Sonydy in one minute

https://github.com/user-attachments/assets/eb0cbc2c-a1d5-4478-80e6-cdb0ddde582a

## Keyboard shortcuts

| Shortcut | Action |
| --- | --- |
| `Space` | Play or pause |
| `Ctrl+K` | Search for a track, an artist or an album |
| `←` / `→` | Back or forward 5 seconds |
| `Shift+←` / `Shift+→` | Previous or next track |
| `↑` / `↓` | Volume up or down |
| `M` | Mute or unmute |
| `Esc` | Close the player, a dialog or the search |

Media keys and your desktop's player controls work too, through MPRIS.

## Roadmap

- **Next:** packages for the AUR and Flathub, then `npx sonydy` and `cargo install sonydy`.
- **Later:** Sonydy on macOS and Windows.
- **Exploring:** an Android app built on the same audio engine.

Follow the progress in the [milestones](https://github.com/LambertMondo/Sonydy/milestones).

## License

Sonydy is free software under the [GNU AGPL-3.0](LICENSE). A commercial license is available for uses outside the AGPL's terms: contact [@LambertMondo](https://github.com/LambertMondo). Because of this dual license, contributors will be asked to sign a contributor license agreement.
